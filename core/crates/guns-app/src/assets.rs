//! The files the game is made of. A shell knows where they are; this knows what they are for.

use crate::land::Terrain;
use crate::settings::Settings;
use guns_core::{JetKind, Livery, V3};
use guns_render::Renderer;
use guns_render::guns_world::{Map, maps};
use guns_render::jets::{AircraftFiles, CockpitFiles};
use guns_render::land::LandFiles;

/// Every file but the map's own, by its place in the assets folder.
pub const FILES: [&str; 10] = [
    "scenery/scenery.gws",
    "models/f15_lod0.glb",
    "models/f15_lod1.glb",
    "models/f15_lod2.glb",
    "models/f15_color.webp",
    "models/f15_detail.webp",
    "models/f15_blue_color.webp",
    "models/cockpit.glb",
    "models/cockpit_color.webp",
    "models/cockpit_detail.webp",
];

/// The runway's lights, bright enough to find it by in the evening sun.
pub const RUNWAY_LAMPS: f32 = 150.0;

/// The big aircraft, which are small files: see assets/models/heavies.py.
/// The web page has them as files of their own, and brings them in when the flight has begun.
#[cfg(not(target_arch = "wasm32"))]
macro_rules! heavy {
    ($name:literal) => {
        include_bytes!(concat!("../../../assets/models/", $name))
    };
}
#[cfg(not(target_arch = "wasm32"))]
const HEAVIES: [&[u8]; 6] = [heavy!("airlifter.glb"), heavy!("airlifter_open.glb"), heavy!("tanker.glb"), heavy!("radar.glb"), heavy!("heavies_color.png"), heavy!("heavies_detail.png")];

/// Bring in the aircraft that are only ever company. Without them their places are empty.
#[cfg(not(target_arch = "wasm32"))]
pub fn load_heavies(renderer: &mut Renderer) -> Result<(), String> {
    load_heavies_from(renderer, HEAVIES)
}

/// The same from files: an airlifter, the same standing with its ramp down, a tanker, the radar's aircraft, and the colour and detail that they share.
pub fn load_heavies_from(renderer: &mut Renderer, [airlifter, open, tanker, radar, color, detail]: [&[u8]; 6]) -> Result<(), String> {
    let kinds = [(JetKind::Airlifter, airlifter), (JetKind::OpenAirlifter, open), (JetKind::Tanker, tanker), (JetKind::Radar, radar)].map(|(kind, model)| (kind, [model; 3]));
    let files = AircraftFiles { kinds: &kinds, detail, colors: &[(Livery::Raptor, color)] };
    renderer.jets.load(&renderer.gpu, &files).map_err(|e| format!("the big aircraft: {e}"))
}

/// A map's own files.
pub struct World {
    pub map: &'static Map,
    /// Its terrain, and its roads and towns if it has them.
    pub terrain: Vec<u8>,
    pub built: Option<[Vec<u8>; 2]>,
}

impl World {
    pub fn read(folder: &std::path::Path, map: &'static Map) -> Result<World, String> {
        Self::read_pack(&folder.join("world"), map)
    }

    fn read_pack(folder: &std::path::Path, map: &'static Map) -> Result<World, String> {
        let of_map = |name: &str| read(folder, name);
        let built = map.roads.zip(map.towns).map(|(roads, towns)| Ok::<_, String>([of_map(roads)?, of_map(towns)?])).transpose()?;
        Ok(World { map, terrain: of_map(map.world)?, built })
    }

    pub fn built(&self) -> Option<[&[u8]; 2]> {
        self.built.as_ref().map(|[roads, towns]| [&roads[..], &towns[..]])
    }
}

fn read(folder: &std::path::Path, name: &str) -> Result<Vec<u8>, String> {
    std::fs::read(folder.join(name)).map_err(|e| format!("{name}: {e}"))
}

pub struct Assets {
    /// What [`FILES`] hold, in the same order.
    pub files: [Vec<u8>; FILES.len()],
    pub world: World,
    /// Where the sun will be.
    pub sun: V3,
}

impl Assets {
    /// Read them all from a folder on disk, with the first map.
    pub fn read(folder: &std::path::Path) -> Result<Assets, String> {
        Assets::read_with(folder, &maps::CANYON)
    }

    /// Read them all, with the map that whoever left these settings was flying over.
    pub fn read_for(folder: &std::path::Path, saved: &[u8]) -> Result<Assets, String> {
        let settings = Settings::read(saved);
        let map = settings.map();
        Assets::read_at(folder, map, settings.when.conditions(map).sun)
    }

    pub fn read_with(folder: &std::path::Path, map: &'static Map) -> Result<Assets, String> {
        Assets::read_at(folder, map, Settings::default().when.conditions(map).sun)
    }

    fn read_at(folder: &std::path::Path, map: &'static Map, sun: V3) -> Result<Assets, String> {
        Self::with_world(folder, World::read(folder, map)?, sun)
    }

    /// Separate optional map packs from the shared aircraft, scenery and sound files.
    pub fn pacific(folder: &std::path::Path, pack: &std::path::Path) -> Result<Assets, String> {
        let map = &maps::PACIFIC;
        let world = World::read_pack(pack, map)?;
        let sun = crate::when::DriveSky::default().conditions(map, 0., 0.).sun;
        Self::with_world(folder, world, sun)
    }

    fn with_world(folder: &std::path::Path, world: World, sun: V3) -> Result<Assets, String> {
        let mut files: [Vec<u8>; FILES.len()] = Default::default();
        for (bytes, name) in files.iter_mut().zip(FILES) {
            *bytes = read(folder, name)?;
        }
        Ok(Assets { files, world, sun })
    }

    /// Hand them to the renderer. Returns the land, for the flight to stand on.
    pub fn load(&self, renderer: &mut Renderer) -> Result<Terrain, String> {
        let [scenery, _, _, _, _, _, _, cockpit, cockpit_color, cockpit_detail] = &self.files;
        renderer.land.season.lamps = RUNWAY_LAMPS;
        let gpu = &renderer.gpu;
        renderer.land.load(gpu, &LandFiles { world: &self.world.terrain, built: self.world.built(), scenery, sun: self.sun }).map_err(|e| format!("the land: {e}"))?;
        self.load_jet(renderer)?;
        #[cfg(not(target_arch = "wasm32"))]
        load_heavies(renderer)?;
        let gpu = &renderer.gpu;
        let inside = CockpitFiles { model: cockpit, color: cockpit_color, detail: cockpit_detail };
        renderer.jets.load_cockpit(gpu, &inside).map_err(|e| format!("the cockpit: {e}"))?;
        Terrain::of(&renderer.land).ok_or_else(|| "the land has no ground".into())
    }

    /// The fighter from outside, in both its paints.
    pub fn load_jet(&self, renderer: &mut Renderer) -> Result<(), String> {
        let [_, near, middle, far, color, detail, blue, ..] = &self.files;
        let jet = AircraftFiles { kinds: &[(JetKind::F22, [near, middle, far])], detail, colors: &[(Livery::Raptor, color), (Livery::Regular, blue)] };
        renderer.jets.load(&renderer.gpu, &jet).map_err(|e| format!("the jet: {e}"))
    }
}
