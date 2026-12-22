//! The files the game is made of. A shell knows where they are; this knows what they are for.

use crate::app::SKY;
use guns_core::{JetKind, Livery};
use guns_render::Renderer;
use guns_render::guns_world::Ground;
use guns_render::jets::{AircraftFiles, CockpitFiles};
use guns_render::land::LandFiles;
use std::sync::Arc;

/// Every file, by its place in the assets folder.
pub const FILES: [&str; 10] = [
    "world/world.gwp",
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

/// What [`FILES`] hold, in the same order.
pub struct Assets(pub [Vec<u8>; FILES.len()]);

impl Assets {
    /// Read them all from a folder on disk.
    pub fn read(folder: &std::path::Path) -> Result<Assets, String> {
        let mut out = Assets(Default::default());
        for (bytes, name) in out.0.iter_mut().zip(FILES) {
            *bytes = std::fs::read(folder.join(name)).map_err(|e| format!("{name}: {e}"))?;
        }
        Ok(out)
    }

    /// Hand them to the renderer. Returns the ground, for the flight to stand on.
    pub fn load(&self, renderer: &mut Renderer) -> Result<Arc<Ground>, String> {
        let [world, scenery, near, middle, far, color, detail, cockpit, cockpit_color, cockpit_detail] = &self.0;
        renderer.land.season.lamps = RUNWAY_LAMPS;
        let gpu = &renderer.gpu;
        renderer.land.load(gpu, &LandFiles { world, scenery, sun: SKY.light().sun }).map_err(|e| format!("the land: {e}"))?;
        let jet = AircraftFiles { kinds: &[(JetKind::F22, [near, middle, far])], detail, colors: &[(Livery::Raptor, color)] };
        renderer.jets.load(gpu, &jet).map_err(|e| format!("the jet: {e}"))?;
        let inside = CockpitFiles { model: cockpit, color: cockpit_color, detail: cockpit_detail };
        renderer.jets.load_cockpit(gpu, &inside).map_err(|e| format!("the cockpit: {e}"))?;
        renderer.land.ground().cloned().ok_or_else(|| "the land has no ground".into())
    }
}
