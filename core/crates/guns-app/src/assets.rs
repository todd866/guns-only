//! The files the game is made of. A shell knows where they are; this knows what they are for.

use crate::app::SKY;
use guns_core::{JetKind, Livery};
use guns_render::Renderer;
use guns_render::guns_world::{Ground, Map, maps};
use guns_render::jets::{AircraftFiles, CockpitFiles};
use guns_render::land::LandFiles;
use std::sync::Arc;

/// Every file but the map's own, by its place in the assets folder.
pub const FILES: [&str; 9] = [
    "scenery/scenery.gws",
    "models/f22_lod0.glb",
    "models/f22_lod1.glb",
    "models/f22_lod2.glb",
    "models/f22_color.png",
    "models/f22_detail.png",
    "models/cockpit.glb",
    "models/cockpit_color.png",
    "models/cockpit_detail.png",
];

/// The runway's lights, bright enough to find it by in the evening sun.
pub const RUNWAY_LAMPS: f32 = 150.0;

pub struct Assets {
    /// What [`FILES`] hold, in the same order.
    pub files: [Vec<u8>; FILES.len()],
    /// The map's terrain, and its roads and towns if it has them.
    pub world: Vec<u8>,
    pub built: Option<[Vec<u8>; 2]>,
}

/// The big aircraft, which are small files: see assets/models/heavies.py.
macro_rules! heavy {
    ($name:literal) => {
        include_bytes!(concat!("../../../assets/models/", $name))
    };
}
const HEAVIES: [(JetKind, &[u8]); 3] =
    [(JetKind::Airlifter, heavy!("airlifter.glb")), (JetKind::Tanker, heavy!("tanker.glb")), (JetKind::Radar, heavy!("radar.glb"))];

/// Bring in the aircraft that are only ever company. Without them their places are empty.
pub fn load_heavies(renderer: &mut Renderer) -> Result<(), String> {
    let kinds = HEAVIES.map(|(kind, model)| (kind, [model; 3]));
    let files = AircraftFiles { kinds: &kinds, detail: heavy!("heavies_detail.png"), colors: &[(Livery::Raptor, heavy!("heavies_color.png"))] };
    renderer.jets.load(&renderer.gpu, &files).map_err(|e| format!("the big aircraft: {e}"))
}

impl Assets {
    /// Read them all from a folder on disk, with the first map.
    pub fn read(folder: &std::path::Path) -> Result<Assets, String> {
        Assets::read_with(folder, &maps::CANYON)
    }

    /// Read them all, with the map of the mission.
    pub fn read_with(folder: &std::path::Path, map: &Map) -> Result<Assets, String> {
        let read = |name: &str| std::fs::read(folder.join(name)).map_err(|e| format!("{name}: {e}"));
        let mut files: [Vec<u8>; FILES.len()] = Default::default();
        for (bytes, name) in files.iter_mut().zip(FILES) {
            *bytes = read(name)?;
        }
        let of_map = |name: &str| read(&format!("world/{name}"));
        let built = match (map.roads, map.towns) {
            (Some(roads), Some(towns)) => Some([of_map(roads)?, of_map(towns)?]),
            _ => None,
        };
        Ok(Assets { files, world: of_map(map.world)?, built })
    }

    /// Hand them to the renderer. Returns the ground, for the flight to stand on.
    pub fn load(&self, renderer: &mut Renderer) -> Result<Arc<Ground>, String> {
        let [scenery, near, middle, far, color, detail, cockpit, cockpit_color, cockpit_detail] = &self.files;
        renderer.land.season.lamps = RUNWAY_LAMPS;
        let gpu = &renderer.gpu;
        renderer.land.load(gpu, &LandFiles { world: &self.world, built: self.built.as_ref().map(|[r, t]| [&r[..], &t[..]]), scenery, sun: SKY.light().sun }).map_err(|e| format!("the land: {e}"))?;
        let jet = AircraftFiles { kinds: &[(JetKind::F22, [near, middle, far])], detail, colors: &[(Livery::Raptor, color)] };
        renderer.jets.load(gpu, &jet).map_err(|e| format!("the jet: {e}"))?;
        load_heavies(renderer)?;
        let gpu = &renderer.gpu;
        let inside = CockpitFiles { model: cockpit, color: cockpit_color, detail: cockpit_detail };
        renderer.jets.load_cockpit(gpu, &inside).map_err(|e| format!("the cockpit: {e}"))?;
        renderer.land.ground().cloned().ok_or_else(|| "the land has no ground".into())
    }
}
