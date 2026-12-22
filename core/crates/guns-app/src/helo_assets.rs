//! The helicopter's files. They are apart from the jet's, so that a page that never flies one need not fetch
//! them.

use guns_core::{JetKind, Livery};
use guns_render::Renderer;
use guns_render::jets::{AircraftFiles, CockpitFiles};
use guns_render::models::flat;
use guns_render::models::textures::Picture;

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

/// Where the pictures of each skin are in [`HELO_FILES`]: colour, then detail. Two liveries share one detail.
pub const SKINS: [(usize, usize); 4] = [(4, 3), (5, 3), (7, 8), (13, 12)];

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

    /// The slow half of the work, for a thread that no picture waits for: unpack the skins and work out their
    /// smaller sizes.
    pub fn prepared(mut self) -> Result<HeloAssets, String> {
        for (color, detail) in SKINS {
            let [c, d] = [color, detail].map(|i| Picture::read(&self.0[i]).map_err(|e| format!("{}: {e}", HELO_FILES[i])));
            let [c, d] = flat::flatten(c?, d?).map_err(|e| format!("{}: {e}", HELO_FILES[color]))?;
            // The last skin to use a detail picture is the one that may put it away.
            self.0[color] = c;
            if !SKINS.iter().any(|(other, same)| *same == detail && *other > color) {
                self.0[detail] = d;
            }
        }
        Ok(self)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_skin_is_a_colour_and_its_own_detail() {
        for (color, detail) in SKINS {
            let family = HELO_FILES[detail].trim_end_matches("_detail.webp");
            assert!(HELO_FILES[color].starts_with(family) && HELO_FILES[color].ends_with("_color.webp"));
        }
    }

    #[test]
    fn they_can_all_be_read_and_prepared() {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets");
        let files = HeloAssets::read(folder.as_ref()).unwrap().prepared().unwrap();
        for (color, detail) in SKINS {
            assert!(flat::is_flat(&files.0[color]) && flat::is_flat(&files.0[detail]));
        }
    }
}
