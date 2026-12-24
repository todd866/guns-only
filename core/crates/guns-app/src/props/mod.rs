//! What stands on the map on some days of a campaign and not on others, and what is missing on some that is there on the rest. A
//! text file says so: see `docs/game/props.md`. read.rs reads it, this puts it on the ground, and check.rs reads it over.

#[cfg(not(target_arch = "wasm32"))]
pub mod check;
pub mod read;

use crate::inbox::mail::Need;
use crate::land::Land;
use crate::quad::room::Block;
use crate::wheels::under::Solid;
use guns_core::units::deg;
use guns_core::{Quat, V3, v3};
use guns_render::guns_life::traffic::size;
use guns_render::guns_life::{Body, Shape};
use guns_render::guns_world::base;
use guns_render::guns_world::roads::Kind as Way;
use guns_render::models::living::props::PIECE;

/// What it is. How much `size` is of each is in [`Kind::size`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Mast,
    Cars,
    Sandbags,
    NettedTank,
    Boards,
    Trailer,
    Cones,
    RoadWorks,
    Train,
    SnowFence,
    /// Nothing, where an aircraft is parked on other days.
    Missing,
}

impl Kind {
    pub const WORDS: [(&str, Kind); 11] = [
        ("mast", Kind::Mast), ("cars", Kind::Cars), ("sandbags", Kind::Sandbags), ("netted-tank", Kind::NettedTank), ("boards", Kind::Boards), ("trailer", Kind::Trailer),
        ("cones", Kind::Cones), ("road-works", Kind::RoadWorks), ("train", Kind::Train), ("snow-fence", Kind::SnowFence), ("missing-aircraft", Kind::Missing),
    ];
    /// The size of one that does not say, and the most.
    fn size(self) -> (u32, u32) {
        match self {
            // Pieces of six metres.
            Kind::Mast => (5, 20),
            Kind::Cars => (6, 30),
            // Lengths of two metres, of three, and of three between one cone and the next.
            Kind::Sandbags => (4, 40),
            Kind::SnowFence => (10, 60),
            Kind::Cones => (6, 60),
            // Metres of its radius.
            Kind::NettedTank => (6, 20),
            // Windows in a row.
            Kind::Boards => (1, 12),
            // Metres from the board at one end to the board at the other.
            Kind::RoadWorks => (18, 60),
            // Wagons, behind one engine.
            Kind::Train => (8, 40),
            Kind::Trailer | Kind::Missing => (1, 1),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Prop {
    pub line: usize,
    pub id: String,
    pub kind: Kind,
    /// East and north, metres.
    pub at: [f64; 2],
    pub heading_deg: f64,
    pub size: u32,
    /// The first and the last day that it is there.
    pub days: [u32; 2],
    pub needs: Vec<Need>,
    /// It says that it is in the way of a road.
    pub blocks: bool,
}

/// One piece of a prop, where it is.
#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub shape: Shape,
    pub at: V3,
    pub turn: Quat,
    pub scale: f32,
    pub tint: [f32; 3],
    /// Half of its width and length and its whole height, for whoever runs into it. Nothing for what is on another piece.
    pub solid: Option<[f64; 3]>,
    /// How far its middle is ahead of `at`.
    pub ahead: f64,
}

const PAINTS: [[f32; 3]; 5] = [[0.62, 0.62, 0.60], [0.30, 0.31, 0.32], [0.34, 0.025, 0.020], [0.035, 0.085, 0.21], [0.42, 0.43, 0.45]];
/// Higher than any car, metres.
const TALL: f64 = 3.5;
/// From one wagon to the next.
const WAGON: f64 = 17.5;

impl Prop {
    /// How far its middle or its first piece is from its farthest.
    pub fn reach(&self) -> f64 {
        let n = f64::from(self.size);
        match self.kind {
            Kind::Mast | Kind::Trailer | Kind::Missing => 5.0,
            Kind::NettedTank => 1.9 * n,
            Kind::Cars => 7.0 * n,
            Kind::Sandbags | Kind::Boards => 2.5 * n,
            Kind::SnowFence | Kind::Cones => 3.0 * n,
            Kind::RoadWorks => n + 3.0,
            Kind::Train => WAGON * (n + 1.0),
        }
    }

    /// Everything that it is made of, standing on this ground.
    pub fn pieces(&self, land: &dyn Land) -> Vec<Piece> {
        let heading = deg(self.heading_deg);
        let ahead = V3::from_heading(heading, 0.0);
        let right = v3(ahead.z, 0.0, -ahead.x);
        let place = |r: f64, a: f64| { let p = v3(self.at[0], 0.0, self.at[1]) + right * r + ahead * a; V3 { y: land.height(p.x, p.z), ..p } };
        let turn = Quat::from_heading_pitch_bank(heading, 0.0, 0.0);
        let piece = |shape, at: V3, half: f64, long: f64, tall: f64| Piece { shape, at, turn, scale: 1.0, tint: PAINTS[0], solid: Some([half, long, tall]), ahead: 0.0 };
        let n = self.size as usize;
        let row = move |step: f64| (0..n).map(move |k| step * k as f64);
        match self.kind {
            Kind::Mast => {
                let foot = place(0.0, 0.0);
                let high = |k: usize| foot + V3::UP * (f64::from(PIECE) * k as f64);
                let one = |k: usize| Piece { at: high(k), tint: if k.is_multiple_of(2) { [0.50, 0.030, 0.015] } else { PAINTS[0] }, solid: (k == 0).then_some([0.5, 0.5, f64::from(PIECE) * n as f64]), ..piece(Shape::MastPiece, foot, 0.0, 0.0, 0.0) };
                (0..n).map(one).chain([Piece { at: high(n), solid: None, ..piece(Shape::MastLamp, foot, 0.0, 0.0, 0.0) }]).collect()
            }
            Kind::Cars => (0..n)
                .map(|k| {
                    // The same ones every time: no two alike that stand together.
                    let mix = (k * 7 + self.id.len() * 3) % 11;
                    let shape = if mix % 4 == 1 { Shape::Pickup } else { Shape::Car };
                    let long = size(shape).1;
                    // Where a vehicle is said to be is its back axle.
                    let middle = if shape == Shape::Pickup { 1.65 } else { 1.30 };
                    Piece { tint: PAINTS[mix % 5], ahead: middle, ..piece(shape, place(0.12 * (mix as f64 - 5.0) / 5.0, -6.6 * k as f64 - middle), 0.95, 0.5 * long, 1.6) }
                })
                .collect(),
            Kind::Sandbags => row(2.0).map(|a| piece(Shape::Sandbags, place(0.0, a), 0.36, 1.0, 1.05)).collect(),
            Kind::SnowFence => row(3.0).map(|a| piece(Shape::SnowFence, place(0.0, a), 0.10, 1.5, 1.35)).collect(),
            Kind::Cones => row(3.0).map(|a| piece(Shape::Cone, place(0.0, a), 0.2, 0.2, 0.75)).collect(),
            Kind::Boards => row(2.4).map(|r| piece(Shape::Boards, place(r, 0.0), 0.8, 0.09, 2.2)).collect(),
            Kind::NettedTank => {
                let scale = f64::from(self.size) / 6.0;
                vec![Piece { scale: scale as f32, ..piece(Shape::NettedTank, place(0.0, 0.0), 8.6 * scale, 8.6 * scale, 7.5 * scale) }]
            }
            Kind::Trailer => vec![piece(Shape::BoxTrailer, place(0.0, 0.0), 1.25, 4.4, 3.85)],
            Kind::RoadWorks => {
                let long = f64::from(self.size);
                let mut all: Vec<Piece> = [0.0, long].map(|a| piece(Shape::RoadBoard, place(0.0, a), 1.2, 0.12, 1.1)).into();
                let cones = (long / 4.5).floor() as usize;
                for side in [-1.35, 1.35] {
                    all.extend((1..cones).map(|k| piece(Shape::Cone, place(side, long * k as f64 / cones as f64), 0.2, 0.2, 0.75)));
                }
                all.push(piece(Shape::Heap, place(0.1, 0.62 * long), 1.0, 1.5, 0.9));
                all
            }
            Kind::Train => {
                // Along whatever track it is on, or straight if it is on none: the checker says so.
                let track = land.built().and_then(|b| {
                    let rails = b.roads.near(self.at, 30.0).into_iter().filter(|w| b.roads.ways[*w].kind == Way::Rail);
                    rails.map(|w| (b.roads.away(w, self.at), w)).min_by(|a, b| a.0.total_cmp(&b.0)).filter(|(far, _)| *far < 4.0).map(|(_, w)| (b.roads.clone(), w))
                });
                let start = track.as_ref().map_or((0.0, 1.0), |(r, w)| {
                    let steps = (r.ways[*w].length / 2.0) as usize;
                    let off = |k: usize| { let p = r.along(*w, 2.0 * k as f64).0; let d = v3(p[0] - self.at[0], 0.0, p[1] - self.at[1]); d.length_sq() };
                    let here = (0..=steps).min_by(|a, b| off(*a).total_cmp(&off(*b))).unwrap_or(0) as f64 * 2.0;
                    let same = V3::from_heading(r.along(*w, here).1, 0.0).dot(ahead) > 0.0;
                    (here, if same { 1.0 } else { -1.0 })
                });
                let rail = |back: f64| match &track {
                    Some((r, w)) => { let p = r.along(*w, (start.0 - start.1 * back).clamp(0.0, r.ways[*w].length)).0; v3(p[0], land.height(p[0], p[1]) + 0.35, p[1]) }
                    None => place(0.0, -back) + V3::UP * 0.35,
                };
                (0..=n)
                    .map(|k| {
                        let (front, back) = (rail(WAGON * k as f64), rail(WAGON * k as f64 + WAGON - 4.0));
                        let (shape, tint) = if k == 0 { (Shape::Engine, [0.02, 0.055, 0.22]) } else { (Shape::Tanker, [0.045, 0.045, 0.05]) };
                        Piece { turn: Quat::look((front - back).unit_or(ahead), V3::UP), tint, ahead: 6.7, ..piece(shape, back, 1.5, 7.6, 4.0) }
                    })
                    .collect()
            }
            Kind::Missing => Vec::new(),
        }
    }

    /// Which of the aircraft that are parked at home it is about.
    pub fn takes(&self) -> Option<usize> {
        let far = |k: &usize| { let p = base::PARKED[*k].at; v3(p[0] - self.at[0], 0.0, p[1] - self.at[1]).length() };
        (self.kind == Kind::Missing).then(|| (0..base::PARKED.len()).min_by(|a, b| far(a).total_cmp(&far(b)))).flatten().filter(|k| far(k) < 15.0)
    }
}

impl Piece {
    fn middle(&self) -> V3 {
        self.at + self.turn.forward() * self.ahead
    }
    pub fn solid(&self) -> Option<Solid> {
        let [half, long, tall] = self.solid?;
        let m = self.middle();
        Some(Solid { at: [m.x, m.z], heading: self.turn.forward().heading(), half: [half, long], top: self.at.y + tall, vel: V3::ZERO, who: 3 })
    }
    fn block(&self) -> Option<Block> {
        let [half, long, tall] = self.solid?;
        Some(Block { mid: self.middle() + V3::UP * (0.5 * tall), att: self.turn, half: v3(half, 0.5 * tall, long) })
    }
}

/// What a campaign has of them, and what of that is on the ground today.
#[derive(Clone, Debug, Default)]
pub struct Props {
    all: Vec<Prop>,
    /// The day, and how much had been done by then, that `here` is for.
    of: Option<(u32, usize)>,
    here: Vec<Piece>,
    /// Those that are in the way of a road.
    barred: Vec<V3>,
    missing: Vec<usize>,
}

impl Props {
    pub fn new(all: Vec<Prop>) -> Props {
        Props { all, ..Default::default() }
    }

    /// Put out what belongs to this day. True if that is something else than before.
    pub fn lay_out(&mut self, inbox: &crate::inbox::Inbox, land: &dyn Land) -> bool {
        let now = inbox.stands_at();
        if self.of == Some(now) {
            return false;
        }
        self.of = Some(now);
        let today: Vec<&Prop> = self.all.iter().filter(|p| (p.days[0]..=p.days[1]).contains(&now.0) && inbox.meets(&p.needs)).collect();
        self.here = today.iter().flat_map(|p| p.pieces(land)).collect();
        self.barred = today.iter().filter(|p| p.blocks).flat_map(|p| p.pieces(land)).filter(|p| p.solid.is_some()).map(|p| p.middle()).collect();
        self.missing = today.iter().filter_map(|p| p.takes()).collect();
        true
    }
    /// Another map has come, or other days.
    pub fn forget(&mut self) {
        self.of = None;
    }

    /// How many pieces stand about today.
    pub fn count(&self) -> usize {
        self.here.len()
    }
    pub fn missing(&self) -> &[usize] {
        &self.missing
    }
    pub fn solids(&self) -> Vec<Solid> {
        self.here.iter().filter_map(Piece::solid).collect()
    }
    /// Those that are as tall as a building: masts, trains, tanks and trailers. Nothing that flies gets through them.
    pub fn tall(&self) -> Vec<Solid> {
        self.here.iter().filter(|p| p.solid.is_some_and(|[.., tall]| tall > TALL)).filter_map(Piece::solid).collect()
    }
    /// The same for something that flies, no farther than this from it.
    pub fn blocks(&self, round: V3, reach: f64) -> impl Iterator<Item = Block> {
        self.here.iter().filter(move |p| (p.at - round).length() < reach).filter_map(Piece::block)
    }
    /// What is in the way of a road, no farther than this.
    pub fn barred(&self, round: V3, reach: f64) -> impl Iterator<Item = V3> {
        self.barred.iter().copied().filter(move |p| (*p - round).length_sq() < reach * reach)
    }

    /// Those that can be made out from here.
    pub fn bodies(&self, eye: V3) -> impl Iterator<Item = Body> {
        // Smaller than half a pixel or so of a television's picture it is not there.
        let seen = move |p: &&Piece| { let across = p.solid.map_or(3.0, |s| s[0].max(s[1]).max(0.5 * s[2]).min(6.0)); (p.at - eye).length_sq() < (1_300.0 * across) * (1_300.0 * across) };
        self.here.iter().filter(seen).map(|p| Body { shape: p.shape, at: p.at, turn: p.turn, scale: p.scale, tint: p.tint, pose: [if p.shape == Shape::MastPiece { p.solid.map_or(0.0, |s| s[2] as f32) } else { 0.0 }, 0.0, 0.0, 0.0], vel: V3::ZERO })
    }
}
