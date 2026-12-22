//! The files the game is made of. A shell knows where they are; this knows what they are for.

use crate::app::sky;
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
    pub map: &'static Map,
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

/// Terrain, roads and towns.
#[allow(clippy::type_complexity)]
fn of_map(map: &Map, read: impl Fn(&str) -> Result<Vec<u8>, String>) -> Result<(Vec<u8>, Option<[Vec<u8>; 2]>), String> {
    let read = |name: &str| read(&format!("world/{name}"));
    let built = match (map.roads, map.towns) {
        (Some(roads), Some(towns)) => Some([read(roads)?, read(towns)?]),
        _ => None,
    };
    Ok((read(map.world)?, built))
}

impl Assets {
    /// Read them all from a folder on disk, with the first map.
    pub fn read(folder: &std::path::Path) -> Result<Assets, String> {
        Assets::read_with(folder, &maps::CANYON)
    }

    /// Read them all, with the map of the mission.
    pub fn read_with(folder: &std::path::Path, map: &'static Map) -> Result<Assets, String> {
        let read = |name: &str| std::fs::read(folder.join(name)).map_err(|e| format!("{name}: {e}"));
        let mut files: [Vec<u8>; FILES.len()] = Default::default();
        for (bytes, name) in files.iter_mut().zip(FILES) {
            *bytes = read(name)?;
        }
        let (world, built) = of_map(map, read)?;
        Ok(Assets { map, files, world, built })
    }

    /// Read only what another country needs.
    pub fn read_land(folder: &std::path::Path, map: &'static Map) -> Result<Assets, String> {
        let read = |name: &str| std::fs::read(folder.join(name)).map_err(|e| format!("{name}: {e}"));
        let mut files: [Vec<u8>; FILES.len()] = Default::default();
        files[0] = read(FILES[0])?;
        let (world, built) = of_map(map, read)?;
        Ok(Assets { map, files, world, built })
    }

    pub fn scenery(&self) -> &[u8] {
        &self.files[0]
    }

    /// Hand them to the renderer. Returns the ground, for the flight to stand on.
    pub fn load(&self, renderer: &mut Renderer) -> Result<Arc<Ground>, String> {
        let [_, near, middle, far, color, detail, cockpit, cockpit_color, cockpit_detail] = &self.files;
        self.load_land(renderer)?;
        let gpu = &renderer.gpu;
        let jet = AircraftFiles { kinds: &[(JetKind::F22, [near, middle, far])], detail, colors: &[(Livery::Raptor, color)] };
        renderer.jets.load(gpu, &jet).map_err(|e| format!("the jet: {e}"))?;
        load_heavies(renderer)?;
        let gpu = &renderer.gpu;
        let inside = CockpitFiles { model: cockpit, color: cockpit_color, detail: cockpit_detail };
        renderer.jets.load_cockpit(gpu, &inside).map_err(|e| format!("the cockpit: {e}"))?;
        renderer.land.ground().cloned().ok_or_else(|| "the land has no ground".into())
    }

    /// The land by itself.
    pub fn load_land(&self, renderer: &mut Renderer) -> Result<Arc<Ground>, String> {
        renderer.land.season.lamps = RUNWAY_LAMPS;
        let sun = sky(self.map).light().sun;
        let gpu = &renderer.gpu;
        let scenery = &self.files[0];
        renderer.land.load(gpu, &LandFiles { world: &self.world, built: self.built.as_ref().map(|[r, t]| [&r[..], &t[..]]), scenery, sun }).map_err(|e| format!("the land: {e}"))?;
        renderer.land.ground().cloned().ok_or_else(|| "the land has no ground".into())
    }
}
