//! The helicopter's files. They are apart from the jet's, so that a page that never flies one need not fetch
//! them.

use guns_core::{JetKind, Livery};
use guns_render::Renderer;
use guns_render::jets::{AircraftFiles, CockpitFiles};

/// Every file, by its place in the assets folder.
pub const HELO_FILES: [&str; 14] = [
    "models/heron_lod0.glb",
    "models/heron_lod1.glb",
    "models/heron_lod2.glb",
    "models/heron_detail.webp",
    "models/heron_army_color.webp",
    "models/heron_navy_color.webp",
    "models/heron_cockpit.glb",
    "models/heron_cockpit_color.webp",
    "models/heron_cockpit_detail.webp",
    "models/ship_lod0.glb",
    "models/ship_lod1.glb",
    "models/ship_lod2.glb",
    "models/ship_detail.webp",
    "models/ship_color.webp",
];

/// What [`HELO_FILES`] hold, in the same order.
pub struct HeloAssets(pub [Vec<u8>; HELO_FILES.len()]);

impl HeloAssets {
    pub fn read(folder: &std::path::Path) -> Result<HeloAssets, String> {
        let mut out = HeloAssets(Default::default());
        for (bytes, name) in out.0.iter_mut().zip(HELO_FILES) {
            *bytes = std::fs::read(folder.join(name)).map_err(|e| format!("{name}: {e}"))?;
        }
        Ok(out)
    }

    /// Hand them to the renderer, beside the jet and its cockpit. Takes a moment: do it behind a cut.
    pub fn load(&self, renderer: &mut Renderer) -> Result<(), String> {
        let [near, middle, far, detail, army, navy, inside, inside_color, inside_detail, ship0, ship1, ship2, ship_detail, ship_color] = &self.0;
        let gpu = &renderer.gpu;
        let heron = AircraftFiles { kinds: &[(JetKind::Heron, [near, middle, far])], detail, colors: &[(Livery::Army, army), (Livery::Navy, navy)] };
        renderer.jets.load(gpu, &heron).map_err(|e| format!("the helicopter: {e}"))?;
        let cockpit = CockpitFiles { model: inside, color: inside_color, detail: inside_detail };
        renderer.jets.load_cockpit_of(gpu, JetKind::Heron, &cockpit).map_err(|e| format!("the helicopter's cockpit: {e}"))?;
        let ship = AircraftFiles { kinds: &[(JetKind::Ship, [ship0, ship1, ship2])], detail: ship_detail, colors: &[(Livery::Navy, ship_color)] };
        renderer.jets.load(gpu, &ship).map_err(|e| format!("the ship: {e}"))
    }
}
