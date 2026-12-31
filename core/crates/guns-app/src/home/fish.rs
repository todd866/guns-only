//! Real Alaskan freshwater fish species of Anchorage-area lakes (Sand Lake / Jewel Lake basin),
//! sourced from Alaska Department of Fish and Game (ADF&G) species profiles in `docs/game/facts.md`,
//! plus the visual Fish Book that fills in as the player catches each species.

use crate::home::shop::Lure;

/// The four Alaskan seasons that govern which real species are active in the lake.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Season {
    Spring = 0,
    #[default]
    Summer = 1,
    Autumn = 2,
    Winter = 3,
}

impl Season {
    pub const ALL: [Season; 4] = [Season::Spring, Season::Summer, Season::Autumn, Season::Winter];

    pub fn next(self) -> Season {
        Season::ALL[(self as usize + 1) % 4]
    }

    pub fn label(self) -> &'static str {
        match self {
            Season::Spring => "SPRING",
            Season::Summer => "SUMMER",
            Season::Autumn => "AUTUMN",
            Season::Winter => "WINTER",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Season::Spring => "spring",
            Season::Summer => "summer",
            Season::Autumn => "autumn",
            Season::Winter => "winter",
        }
    }

    pub fn read(word: &str) -> Option<Season> {
        match word {
            "spring" => Some(Season::Spring),
            "summer" => Some(Season::Summer),
            "autumn" => Some(Season::Autumn),
            "winter" => Some(Season::Winter),
            _ => None,
        }
    }

    /// Day of the year used for sky lighting in `guns_app::when::Conditions`.
    pub fn day_of_year(self) -> f64 {
        match self {
            Season::Spring => 142.0, // Late May (ice-out)
            Season::Summer => 196.0, // Mid July
            Season::Autumn => 255.0, // Mid September
            Season::Winter => 335.0, // Early December
        }
    }

    /// Season bitmask bit.
    pub const fn bit(self) -> u8 {
        1u8 << (self as u8)
    }
}

/// Real Alaskan freshwater fish species documented in `docs/game/facts.md`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(usize)]
pub enum Species {
    RainbowTrout = 0,
    ArcticChar = 1,
    ArcticGrayling = 2,
    LandlockedChinook = 3,
    LandlockedCoho = 4,
    DollyVarden = 5,
}

/// Biological and visual profile of one real Alaskan fish species.
#[derive(Clone, Copy, Debug)]
pub struct SpeciesInfo {
    pub species: Species,
    pub id: &'static str,
    pub name: &'static str,
    pub latin: &'static str,
    /// Bitmask of [`Season::bit`] when this species is actively caught here (ADF&G).
    pub seasons: u8,
    /// Typical lake length range (cm) from ADF&G profiles.
    pub min_cm: u16,
    pub max_cm: u16,
    /// Length (cm) above which a catch counts as a big trophy specimen.
    pub trophy_cm: u16,
    /// Fulton condition factor K (g / cm^3 * 100) for believable weight estimates (judgement).
    pub condition_k: f64,
    /// Favourite lure (gives higher bite chance and slightly bigger fish).
    pub favorite_lure: Lure,
    /// Base pretend-money value at the tackle shop counter (invented).
    pub base_coins: u32,
    /// Linear RGB coat color for the 3D fish model and Fish Book card.
    pub tint: [f32; 3],
    /// Secondary stripe/spot accent for the visual Fish Book icon.
    pub accent: [f32; 3],
    /// Relative fighting liveliness (0.4 gentle .. 1.0 spirited).
    pub fight: f64,
}

const SPRING: u8 = Season::Spring.bit();
const SUMMER: u8 = Season::Summer.bit();
const AUTUMN: u8 = Season::Autumn.bit();
const WINTER: u8 = Season::Winter.bit();

/// All six real Anchorage-area Alaskan freshwater species.
pub const SPECIES: [SpeciesInfo; 6] = [
    SpeciesInfo {
        species: Species::RainbowTrout,
        id: "rainbow-trout",
        name: "RAINBOW TROUT",
        latin: "ONCORHYNCHUS MYKISS",
        seasons: SPRING | SUMMER | AUTUMN | WINTER,
        min_cm: 20,
        max_cm: 45,
        trophy_cm: 38,
        condition_k: 1.12,
        favorite_lure: Lure::Bobber,
        base_coins: 12,
        tint: [0.22, 0.36, 0.28],
        accent: [0.85, 0.28, 0.42],
        fight: 0.55,
    },
    SpeciesInfo {
        species: Species::ArcticChar,
        id: "arctic-char",
        name: "ARCTIC CHAR",
        latin: "SALVELINUS ALPINUS",
        seasons: SPRING | SUMMER | AUTUMN | WINTER,
        min_cm: 26,
        max_cm: 62,
        trophy_cm: 50,
        condition_k: 1.08,
        favorite_lure: Lure::Spoon,
        base_coins: 24,
        tint: [0.24, 0.26, 0.16],
        accent: [0.92, 0.32, 0.08],
        fight: 0.85,
    },
    SpeciesInfo {
        species: Species::ArcticGrayling,
        id: "arctic-grayling",
        name: "ARCTIC GRAYLING",
        latin: "THYMALLUS ARCTICUS",
        seasons: SPRING | SUMMER | AUTUMN,
        min_cm: 24,
        max_cm: 46,
        trophy_cm: 40,
        condition_k: 1.02,
        favorite_lure: Lure::DryFly,
        base_coins: 18,
        tint: [0.28, 0.34, 0.46],
        accent: [0.46, 0.34, 0.85],
        fight: 0.62,
    },
    SpeciesInfo {
        species: Species::LandlockedChinook,
        id: "landlocked-chinook",
        name: "KING SALMON",
        latin: "ONCORHYNCHUS TSHAWYTSCHA",
        seasons: SPRING | AUTUMN | WINTER,
        min_cm: 22,
        max_cm: 45,
        trophy_cm: 38,
        condition_k: 1.18,
        favorite_lure: Lure::Spoon,
        base_coins: 22,
        tint: [0.20, 0.30, 0.36],
        accent: [0.76, 0.80, 0.84],
        fight: 0.80,
    },
    SpeciesInfo {
        species: Species::LandlockedCoho,
        id: "landlocked-coho",
        name: "SILVER SALMON",
        latin: "ONCORHYNCHUS KISUTCH",
        seasons: SUMMER | AUTUMN,
        min_cm: 24,
        max_cm: 48,
        trophy_cm: 40,
        condition_k: 1.15,
        favorite_lure: Lure::Spinner,
        base_coins: 20,
        tint: [0.34, 0.42, 0.48],
        accent: [0.88, 0.90, 0.94],
        fight: 0.78,
    },
    SpeciesInfo {
        species: Species::DollyVarden,
        id: "dolly-varden",
        name: "DOLLY VARDEN",
        latin: "SALVELINUS MALMA",
        seasons: SPRING | SUMMER | AUTUMN | WINTER,
        min_cm: 20,
        max_cm: 52,
        trophy_cm: 42,
        condition_k: 1.06,
        favorite_lure: Lure::Spinner,
        base_coins: 16,
        tint: [0.20, 0.30, 0.22],
        accent: [0.92, 0.52, 0.44],
        fight: 0.68,
    },
];

impl Species {
    pub const COUNT: usize = 6;
    pub const ALL: [Species; 6] = [
        Species::RainbowTrout,
        Species::ArcticChar,
        Species::ArcticGrayling,
        Species::LandlockedChinook,
        Species::LandlockedCoho,
        Species::DollyVarden,
    ];

    pub fn info(self) -> &'static SpeciesInfo {
        &SPECIES[self as usize]
    }

    pub fn active_in(self, season: Season) -> bool {
        (self.info().seasons & season.bit()) != 0
    }

    pub fn read(id: &str) -> Option<Species> {
        SPECIES.iter().find(|s| s.id == id).map(|s| s.species)
    }
}

/// One caught fish in the player's bucket or mounted on the living-room wall.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CaughtFish {
    pub species: Species,
    pub length_cm: u16,
    pub weight_g: u32,
    pub season: Season,
}

impl CaughtFish {
    /// Deterministic weight estimate from length using the species' Fulton condition factor.
    pub fn from_length(species: Species, length_cm: u16, season: Season) -> CaughtFish {
        let info = species.info();
        let l = f64::from(length_cm);
        let weight_g = ((info.condition_k * l * l * l) / 100.0).round().max(40.0) as u32;
        CaughtFish { species, length_cm, weight_g, season }
    }

    /// Pretend money value when sold at the Tackle Shop counter (scales gently with length).
    pub fn sell_value(&self) -> u32 {
        let info = self.species.info();
        let span = f64::from((info.max_cm - info.min_cm).max(1));
        let share = (f64::from(self.length_cm.saturating_sub(info.min_cm)) / span).clamp(0.0, 1.0);
        let bonus = (f64::from(info.base_coins) * (0.75 + 0.90 * share)).round() as u32;
        bonus.max(info.base_coins / 2).max(5)
    }

    pub fn is_trophy(&self) -> bool {
        self.length_cm >= self.species.info().trophy_cm
    }

    /// Visual 3D model scale (metres; base `Shape::Fish` model is 1.0 m long).
    pub fn model_scale(&self) -> f32 {
        (f32::from(self.length_cm) / 100.0).clamp(0.22, 0.72)
    }
}

/// One species entry in the player's Alaskan Fish Book.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BookEntry {
    pub count: u32,
    pub best_cm: u16,
}

/// The player's Alaskan Fish Book, filling in automatically as each species is caught.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FishBook {
    pub entries: [BookEntry; Species::COUNT],
}

impl FishBook {
    /// Record a caught fish. Returns `(is_new_species, is_new_record)`.
    pub fn record(&mut self, fish: &CaughtFish) -> (bool, bool) {
        let entry = &mut self.entries[fish.species as usize];
        let new_species = entry.count == 0;
        let new_record = fish.length_cm > entry.best_cm;
        entry.count = entry.count.saturating_add(1);
        if new_record {
            entry.best_cm = fish.length_cm;
        }
        (new_species, new_record)
    }

    pub fn discovered(&self) -> usize {
        self.entries.iter().filter(|e| e.count > 0).count()
    }

    pub fn total_caught(&self) -> u32 {
        self.entries.iter().map(|e| e.count).sum()
    }

    pub fn has(&self, species: Species) -> bool {
        self.entries[species as usize].count > 0
    }
}

/// Small deterministic SplitMix64 PRNG so fishing never depends on any clock or OS randomness.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rng(pub u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed ^ 0x9E37_79B9_7F4A_7C15)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform float in `[0.0, 1.0)`.
    pub fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / ((1u64 << 53) as f64)
    }
}

/// Pick a real Alaskan fish active in `season`, weighted by lure match and rod quality.
pub fn roll_catch(season: Season, lure: Lure, rod_tier: usize, rng: &mut Rng) -> CaughtFish {
    let mut weights = [0.0f64; Species::COUNT];
    let mut sum = 0.0;
    for (idx, info) in SPECIES.iter().enumerate() {
        if (info.seasons & season.bit()) == 0 {
            continue;
        }
        let mut w = 1.0;
        if info.favorite_lure == lure {
            w += 2.2;
        }
        // Better lures gently increase odds of rarer/bigger char, grayling & salmon.
        if lure as usize >= 2 && info.base_coins >= 18 {
            w += 0.6;
        }
        weights[idx] = w;
        sum += w;
    }
    let mut pick = rng.unit() * sum;
    let mut chosen = Species::RainbowTrout;
    for (idx, &w) in weights.iter().enumerate() {
        if w <= 0.0 {
            continue;
        }
        if pick <= w {
            chosen = Species::ALL[idx];
            break;
        }
        pick -= w;
    }
    let info = chosen.info();
    // Average of two uniforms gives a natural bell-like fish size; better rods & matching lures nudge bigger!
    let base = 0.5 * (rng.unit() + rng.unit());
    let bonus = 0.06 * rod_tier as f64 + if info.favorite_lure == lure { 0.08 } else { 0.0 };
    let share = (base + bonus).clamp(0.0, 1.0);
    let len = f64::from(info.min_cm) + share * f64::from(info.max_cm - info.min_cm);
    CaughtFish::from_length(chosen, len.round() as u16, season)
}
