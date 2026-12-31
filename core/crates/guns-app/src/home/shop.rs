//! The Tackle Shop and the player's pretend economy: rods, lures, and selling fish.
//!
//! Hard rules: pretend money only, no real purchases, no links, no mystery boxes, no timers,
//! and gear is never lost or broken.

use crate::home::fish::CaughtFish;
use crate::home::sites::Placement;
use guns_core::math::PI;
use guns_core::{Quat, V3, v3};
use guns_render::guns_life::{Body, Shape};
use guns_render::models::living::homestead::SHOP_FLOOR;

/// Starting pretend allowance — enough to buy the first rod and lure right away with change left!
pub const STARTING_COINS: u32 = 25;
/// Maximum fish carried in the catch bucket at once (sell or mount them anytime!).
pub const BUCKET_CAP: usize = 6;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(usize)]
pub enum Rod {
    #[default]
    Pine = 0,
    Birch = 1,
    Spruce = 2,
    Glacier = 3,
}

#[derive(Clone, Copy, Debug)]
pub struct RodSpec {
    pub rod: Rod,
    pub id: &'static str,
    pub name: &'static str,
    /// Pretend money price.
    pub price: u32,
    /// Maximum cast distance out over the lake, metres.
    pub reach_m: f64,
    /// How gently line tension builds (smaller = calmer, easier to land big fish).
    pub tension_ease: f64,
    /// Reel-in pull speed, m/s.
    pub reel_speed: f64,
    /// Linear RGB rod blank tint.
    pub tint: [f32; 3],
}

pub const RODS: [RodSpec; 4] = [
    RodSpec { rod: Rod::Pine, id: "pine", name: "PINE POLE", price: 10, reach_m: 15.0, tension_ease: 1.00, reel_speed: 2.8, tint: [0.46, 0.28, 0.12] },
    RodSpec { rod: Rod::Birch, id: "birch", name: "BIRCH SPIN", price: 30, reach_m: 20.0, tension_ease: 0.85, reel_speed: 3.3, tint: [0.74, 0.66, 0.48] },
    RodSpec { rod: Rod::Spruce, id: "spruce", name: "SPRUCE FLY", price: 65, reach_m: 25.0, tension_ease: 0.72, reel_speed: 3.9, tint: [0.14, 0.44, 0.24] },
    RodSpec { rod: Rod::Glacier, id: "glacier", name: "GLACIER PRO", price: 120, reach_m: 31.0, tension_ease: 0.58, reel_speed: 4.6, tint: [0.16, 0.54, 0.84] },
];

impl Rod {
    pub const ALL: [Rod; 4] = [Rod::Pine, Rod::Birch, Rod::Spruce, Rod::Glacier];
    pub fn spec(self) -> &'static RodSpec {
        &RODS[self as usize]
    }
    pub const fn bit(self) -> u8 {
        1u8 << (self as u8)
    }
    pub fn read(id: &str) -> Option<Rod> {
        RODS.iter().find(|r| r.id == id).map(|r| r.rod)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(usize)]
pub enum Lure {
    #[default]
    Bobber = 0,
    Spinner = 1,
    DryFly = 2,
    Spoon = 3,
}

#[derive(Clone, Copy, Debug)]
pub struct LureSpec {
    pub lure: Lure,
    pub id: &'static str,
    pub name: &'static str,
    pub price: u32,
    /// Shorter wait for a bite (multiplier on wait time).
    pub attract: f64,
    pub tint: [f32; 3],
}

pub const LURES: [LureSpec; 4] = [
    LureSpec { lure: Lure::Bobber, id: "bobber", name: "RED BOBBER", price: 5, attract: 1.00, tint: [0.88, 0.12, 0.08] },
    LureSpec { lure: Lure::Spinner, id: "spinner", name: "SILVER SPINNER", price: 20, attract: 0.85, tint: [0.80, 0.84, 0.90] },
    LureSpec { lure: Lure::DryFly, id: "dry-fly", name: "DRY FLY", price: 35, attract: 0.78, tint: [0.88, 0.70, 0.14] },
    LureSpec { lure: Lure::Spoon, id: "spoon", name: "GOLD SPOON", price: 55, attract: 0.70, tint: [0.95, 0.55, 0.10] },
];

impl Lure {
    pub const ALL: [Lure; 4] = [Lure::Bobber, Lure::Spinner, Lure::DryFly, Lure::Spoon];
    pub fn spec(self) -> &'static LureSpec {
        &LURES[self as usize]
    }
    pub const fn bit(self) -> u8 {
        1u8 << (self as u8)
    }
    pub fn read(id: &str) -> Option<Lure> {
        LURES.iter().find(|l| l.id == id).map(|l| l.lure)
    }
}

/// What the player owns and carries: purely pretend money, tackle gear, and freshly caught fish.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TackleBox {
    /// Pretend money. Never negative, never tied to real purchases.
    pub coins: u32,
    /// Bitmask of owned [`Rod`]s (0 = none bought yet; player can buy Pine Pole right away!).
    pub owned_rods: u8,
    /// Bitmask of owned [`Lure`]s.
    pub owned_lures: u8,
    pub equipped_rod: Rod,
    pub equipped_lure: Lure,
    /// Caught fish waiting to be sold at the Tackle Shop or mounted on the living-room wall!
    pub bucket: Vec<CaughtFish>,
}

impl Default for TackleBox {
    fn default() -> TackleBox {
        TackleBox {
            coins: STARTING_COINS,
            owned_rods: 0,
            owned_lures: 0,
            equipped_rod: Rod::Pine,
            equipped_lure: Lure::Bobber,
            bucket: Vec::new(),
        }
    }
}

impl TackleBox {
    pub fn has_rod(&self, r: Rod) -> bool {
        (self.owned_rods & r.bit()) != 0
    }

    pub fn has_lure(&self, l: Lure) -> bool {
        (self.owned_lures & l.bit()) != 0
    }

    /// True once the player has bought at least one rod and one lure (or always playable with starter gear).
    pub fn has_starter_kit(&self) -> bool {
        self.owned_rods != 0 && self.owned_lures != 0
    }

    /// Next unowned rod to buy at the rod rack.
    pub fn next_rod_to_buy(&self) -> Option<&'static RodSpec> {
        RODS.iter().find(|r| !self.has_rod(r.rod))
    }

    /// Next unowned lure to buy at the lure board.
    pub fn next_lure_to_buy(&self) -> Option<&'static LureSpec> {
        LURES.iter().find(|l| !self.has_lure(l.lure))
    }

    /// Buy the next rod if affordable, or cycle equipped owned rods! Returns true if state changed.
    pub fn interact_rod_rack(&mut self) -> ShopAction {
        if let Some(next) = self.next_rod_to_buy() && self.coins >= next.price {
            self.coins -= next.price;
            self.owned_rods |= next.rod.bit();
            self.equipped_rod = next.rod;
            return ShopAction::BoughtRod(next.rod);
        }
        // Otherwise cycle through owned rods if more than one is owned.
        if self.owned_rods.count_ones() > 1 {
            for step in 1..=Rod::ALL.len() {
                let cand = Rod::ALL[(self.equipped_rod as usize + step) % Rod::ALL.len()];
                if self.has_rod(cand) {
                    self.equipped_rod = cand;
                    return ShopAction::EquippedRod(cand);
                }
            }
        }
        if let Some(next) = self.next_rod_to_buy() {
            ShopAction::NeedMoreCoins(next.price)
        } else {
            ShopAction::EquippedRod(self.equipped_rod)
        }
    }

    /// Buy the next lure if affordable, or cycle equipped owned lures!
    pub fn interact_lure_board(&mut self) -> ShopAction {
        if let Some(next) = self.next_lure_to_buy() && self.coins >= next.price {
            self.coins -= next.price;
            self.owned_lures |= next.lure.bit();
            self.equipped_lure = next.lure;
            return ShopAction::BoughtLure(next.lure);
        }
        if self.owned_lures.count_ones() > 1 {
            for step in 1..=Lure::ALL.len() {
                let cand = Lure::ALL[(self.equipped_lure as usize + step) % Lure::ALL.len()];
                if self.has_lure(cand) {
                    self.equipped_lure = cand;
                    return ShopAction::EquippedLure(cand);
                }
            }
        }
        if let Some(next) = self.next_lure_to_buy() {
            ShopAction::NeedMoreCoins(next.price)
        } else {
            ShopAction::EquippedLure(self.equipped_lure)
        }
    }

    /// Sell all fish currently in the bucket at the Tackle Shop counter.
    pub fn sell_bucket(&mut self) -> (usize, u32) {
        let count = self.bucket.len();
        let earned: u32 = self.bucket.iter().map(CaughtFish::sell_value).sum();
        self.bucket.clear();
        self.coins = self.coins.saturating_add(earned);
        (count, earned)
    }

    /// Add a caught fish to the bucket (if full, keeps the highest-value fish so nothing good is lost).
    pub fn keep_fish(&mut self, fish: CaughtFish) {
        if self.bucket.len() < BUCKET_CAP {
            self.bucket.push(fish);
        } else if let Some((idx, _)) = self.bucket.iter().enumerate().min_by_key(|(_, f)| f.sell_value())
            && fish.sell_value() >= self.bucket[idx].sell_value()
        {
            self.bucket[idx] = fish;
        }
    }

    /// Take the newest fish from the bucket (for mounting on a living-room wall plaque).
    pub fn pop_fish(&mut self) -> Option<CaughtFish> {
        self.bucket.pop()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShopAction {
    BoughtRod(Rod),
    EquippedRod(Rod),
    BoughtLure(Lure),
    EquippedLure(Lure),
    NeedMoreCoins(u32),
}

/// Interactive spots inside the Tackle Shop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShopSpot {
    RodRack,
    LureBoard,
    SellCounter,
}

pub fn shop_spot_local(spot: ShopSpot) -> V3 {
    let fl = f64::from(SHOP_FLOOR);
    match spot {
        ShopSpot::RodRack => v3(-2.65, fl, -0.35),
        ShopSpot::LureBoard => v3(2.65, fl, -0.35),
        ShopSpot::SellCounter => v3(0.0, fl, -0.45),
    }
}

pub fn nearest_shop_spot(place: &Placement, player_world: V3) -> Option<(ShopSpot, V3)> {
    let mut best: Option<(ShopSpot, V3, f64)> = None;
    for spot in [ShopSpot::RodRack, ShopSpot::LureBoard, ShopSpot::SellCounter] {
        let w = place.world(shop_spot_local(spot));
        let d = (w - player_world).flat().length();
        if d < 1.85 && best.is_none_or(|b| d < b.2) {
            best = Some((spot, w, d));
        }
    }
    best.map(|(s, w, _)| (s, w))
}

/// 3D bodies of the Tackle Shop, its glowing open shop sign, and the four display rods on the rack!
pub fn shop_bodies(place: &Placement, tackle: &TackleBox) -> Vec<Body> {
    let mut out = Vec::with_capacity(8);
    let body = |shape, at: V3, turn: Quat, scale: f32, tint: [f32; 3]| Body {
        shape,
        at,
        turn,
        scale,
        tint,
        pose: [0.0; 4],
        vel: V3::ZERO,
    };
    out.push(body(Shape::ShopOuter, place.origin, place.att, 1.0, [1.0, 1.0, 1.0]));
    out.push(body(Shape::ShopInside, place.origin, place.att, 1.0, [0.98, 0.94, 0.84]));
    // Four fishing rods standing upright on the left-wall rod rack!
    let fl = f64::from(SHOP_FLOOR);
    for (i, spec) in RODS.iter().enumerate() {
        let z = -1.65 + i as f64 * 0.85;
        let stand = place.att * Quat::from_heading_pitch_bank(0.5 * PI, 0.42 * PI, 0.0);
        let scale = if tackle.has_rod(spec.rod) { 0.82 } else { 0.95 };
        out.push(body(Shape::FishingRod, place.world(v3(-3.48, fl + 0.18, z)), stand, scale, spec.tint));
    }
    // Display trophy fish plaque behind the shop counter
    let plaque_turn = place.att;
    out.push(body(Shape::HousePlaque, place.world(v3(0.0, 2.05, -3.12)), plaque_turn, 1.35, [1.0, 1.0, 1.0]));
    out.push(body(
        Shape::Fish,
        place.world(v3(0.0, 2.05, -3.02)),
        place.att * Quat::from_heading_pitch_bank(0.5 * PI, 0.0, 0.0),
        0.72,
        [0.24, 0.36, 0.28],
    ));
    out
}
