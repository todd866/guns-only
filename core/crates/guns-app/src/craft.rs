//! What there is to fly. The jet comes with the game. The others have files of their own, apart from the jet's, so
//! that a page that never flies one need not fetch them.

use guns_core::{JetKind, Livery};
use guns_render::Renderer;
use guns_render::jets::{AircraftFiles, CockpitFiles};
use guns_render::models::flat;
use guns_render::models::textures::Picture;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Craft {
    #[default]
    Raptor,
    /// The helicopter, and the ship it lands on.
    Heron,
    /// The trainer.
    Swift,
    /// The small aeroplane on big tyres.
    Cub,
    Gunship,
    /// The textured inside of the pickup truck.
    Pickup,
}

const HERON: [&str; 14] = [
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

const SWIFT: [&str; 8] = [
    "models/swift_lod0.glb",
    "models/swift_lod1.glb",
    "models/swift_lod2.glb",
    "models/swift_detail.webp",
    "models/swift_color.webp",
    "models/swift_cockpit.glb",
    "models/swift_cockpit_color.webp",
    "models/swift_cockpit_detail.webp",
];

const CUB: [&str; 4] = ["models/cub.glb", "models/cub_detail.webp", "models/cub_color.webp", "models/cub_cockpit.glb"];

const PICKUP: [&str; 36] = [
    "models/pickup_cab.glb",
    "models/pickup_cab_light.glb",
    "models/pickup_cab_color.webp",
    "models/pickup_cab_detail.webp",
    "models/pickup_body_lod0.glb",
    "models/pickup_body_tv.glb",
    "models/pickup_body_lod1.glb",
    "models/pickup_body_lod2.glb",
    "models/pickup_body_color.webp",
    "models/pickup_body_detail.webp",
    "models/traffic_color.webp",
    "models/traffic_detail.webp",
    "models/traffic_saloon_lod0.glb",
    "models/traffic_saloon_lod1.glb",
    "models/traffic_saloon_lod2.glb",
    "models/traffic_saloon_lod3.glb",
    "models/traffic_estate_lod0.glb",
    "models/traffic_estate_lod1.glb",
    "models/traffic_estate_lod2.glb",
    "models/traffic_estate_lod3.glb",
    "models/traffic_suv_lod0.glb",
    "models/traffic_suv_lod1.glb",
    "models/traffic_suv_lod2.glb",
    "models/traffic_suv_lod3.glb",
    "models/traffic_work_pickup_lod0.glb",
    "models/traffic_work_pickup_lod1.glb",
    "models/traffic_work_pickup_lod2.glb",
    "models/traffic_work_pickup_lod3.glb",
    "models/traffic_van_lod0.glb",
    "models/traffic_van_lod1.glb",
    "models/traffic_van_lod2.glb",
    "models/traffic_van_lod3.glb",
    "models/traffic_bus_lod0.glb",
    "models/traffic_bus_lod1.glb",
    "models/traffic_bus_lod2.glb",
    "models/traffic_bus_lod3.glb",
];

impl Craft {
    /// Those with files of their own.
    pub const LATER: [Craft; 5] = [Craft::Heron, Craft::Swift, Craft::Cub, Craft::Gunship, Craft::Pickup];

    /// Every file, by its place in the assets folder.
    pub fn files(self) -> &'static [&'static str] {
        match self {
            Craft::Raptor => &[],
            Craft::Heron => &HERON,
            Craft::Swift => &SWIFT,
            Craft::Cub => &CUB,
            Craft::Gunship => &[
                "models/gunship_lod0.glb", "models/gunship_lod1.glb", "models/gunship_lod2.glb",
                "models/gunship_detail.webp", "models/gunship_color.webp", "models/gunship_cockpit.glb",
                "models/gunship_cockpit_color.webp", "models/gunship_cockpit_detail.webp",
            ],
            Craft::Pickup => &PICKUP,
        }
    }

    /// Where the pictures of each skin are in [`Craft::files`]: colour, then detail. Two liveries share one detail.
    pub fn skins(self) -> &'static [(usize, usize)] {
        match self {
            Craft::Raptor => &[],
            Craft::Heron => &[(4, 3), (5, 3), (7, 8), (13, 12)],
            Craft::Swift => &[(4, 3), (6, 7)],
            Craft::Cub => &[(2, 1)],
            Craft::Gunship => &[(4, 3), (6, 7)],
            Craft::Pickup => &[(2, 3), (8, 9), (10, 11)],
        }
    }

    pub(crate) fn on_its_way(self) -> &'static str {
        match self {
            Craft::Heron | Craft::Gunship => "THE HELICOPTER IS ON ITS WAY",
            Craft::Cub => "THE AEROPLANE IS ON ITS WAY",
            Craft::Pickup => "THE PICKUP IS ON ITS WAY",
            _ => "THE TRAINER IS ON ITS WAY",
        }
    }
    pub(crate) fn did_not_come(self) -> &'static str {
        match self {
            Craft::Heron | Craft::Gunship => "THE HELICOPTER DID NOT COME",
            Craft::Cub => "THE AEROPLANE DID NOT COME",
            Craft::Pickup => "THE PICKUP DID NOT COME",
            _ => "THE TRAINER DID NOT COME",
        }
    }
}

/// What the files of one aircraft hold, in the order of [`Craft::files`].
pub struct CraftAssets {
    pub of: Craft,
    pub files: Vec<Vec<u8>>,
}

impl CraftAssets {
    pub fn read(of: Craft, folder: &std::path::Path) -> Result<CraftAssets, String> {
        let read = |name: &&str| std::fs::read(folder.join(name)).map_err(|e| format!("{name}: {e}"));
        Ok(CraftAssets { of, files: of.files().iter().map(read).collect::<Result<_, _>>()? })
    }

    /// The slow half of the work, for a thread that no picture waits for: unpack the skins and work out their
    /// smaller sizes.
    pub fn prepared(mut self) -> Result<CraftAssets, String> {
        let (names, skins) = (self.of.files(), self.of.skins());
        for &(color, detail) in skins {
            let [c, d] = [color, detail].map(|i| Picture::read(&self.files[i]).map_err(|e| format!("{}: {e}", names[i])));
            let [c, d] = flat::flatten(c?, d?).map_err(|e| format!("{}: {e}", names[color]))?;
            // The last skin to use a detail picture is the one that may put it away.
            self.files[color] = c;
            if !skins.iter().any(|(other, same)| *same == detail && *other > color) {
                self.files[detail] = d;
            }
        }
        Ok(self)
    }

    /// Hand them to the renderer, beside the jet and its cockpit. Takes a moment: do it behind a cut.
    pub fn load(&self, renderer: &mut Renderer) -> Result<(), String> {
        let gpu = &renderer.gpu;
        match (self.of, self.files.as_slice()) {
            (Craft::Raptor, _) => Ok(()),
            (
                Craft::Heron,
                [near, middle, far, detail, army, navy, inside, inside_color, inside_detail, ship0, ship1, ship2, ship_detail, ship_color],
            ) => {
                let heron = AircraftFiles { kinds: &[(JetKind::Heron, [near, middle, far])], detail, colors: &[(Livery::Army, army), (Livery::Navy, navy)] };
                renderer.jets.load(gpu, &heron).map_err(|e| format!("the helicopter: {e}"))?;
                let cockpit = CockpitFiles { model: inside, color: inside_color, detail: inside_detail };
                renderer.jets.load_cockpit_of(gpu, JetKind::Heron, &cockpit).map_err(|e| format!("the helicopter's cockpit: {e}"))?;
                let ship = AircraftFiles { kinds: &[(JetKind::Ship, [ship0, ship1, ship2])], detail: ship_detail, colors: &[(Livery::Navy, ship_color)] };
                renderer.jets.load(gpu, &ship).map_err(|e| format!("the ship: {e}"))
            }
            (Craft::Gunship, [near, middle, far, detail, color, model, inside_color, inside_detail]) => {
                let files = AircraftFiles {
                    kinds: &[(JetKind::Gunship, [near, middle, far])], detail, colors: &[(Livery::Army, color)],
                };
                renderer.jets.load(gpu, &files).map_err(|e| format!("tandem: {e}"))?;
                renderer.jets.load_cockpit_of(gpu, JetKind::Gunship, &CockpitFiles { model, color: inside_color, detail: inside_detail })
                    .map_err(|e| format!("tandem cockpit: {e}"))
            }
            (Craft::Swift, [near, middle, far, detail, color, inside, inside_color, inside_detail]) => {
                let swift = AircraftFiles { kinds: &[(JetKind::Swift, [near, middle, far])], detail, colors: &[(Livery::School, color)] };
                renderer.jets.load(gpu, &swift).map_err(|e| format!("the trainer: {e}"))?;
                renderer.jets.make_signer(gpu).map_err(|e| format!("the pilot who makes signs: {e}"))?;
                let cockpit = CockpitFiles { model: inside, color: inside_color, detail: inside_detail };
                renderer.jets.load_cockpit_of(gpu, JetKind::Swift, &cockpit).map_err(|e| format!("the trainer's cockpit: {e}"))
            }
            // It is small enough to be the same at every distance, and from its own seat.
            (Craft::Cub, [body, detail, color, inside]) => {
                let cub = AircraftFiles { kinds: &[(JetKind::Cub, [body, body, body])], detail, colors: &[(Livery::School, color)] };
                renderer.jets.load(gpu, &cub).map_err(|e| format!("the aeroplane: {e}"))?;
                let cockpit = CockpitFiles { model: inside, color, detail };
                renderer.jets.load_cockpit_of(gpu, JetKind::Cub, &cockpit).map_err(|e| format!("the aeroplane's cockpit: {e}"))
            }
            (Craft::Pickup, files) if files.len() == PICKUP.len() => {
                let model = if gpu.quality.detail > 0 { &files[0] } else { &files[1] };
                renderer.jets.load_cab(gpu, &CockpitFiles { model, color: &files[2], detail: &files[3] }).map_err(|e| format!("the pickup cab: {e}"))?;
                let close = if gpu.quality.detail > 0 { &files[4] } else { &files[5] };
                renderer.jets.load_car_body(gpu, &guns_render::jets::CarBodyFiles {
                    levels: [close, &files[6], &files[7]],
                    color: &files[8],
                    detail: &files[9],
                }).map_err(|e| format!("the pickup body: {e}"))?;
                let mut models = [[&[][..]; 4]; 6];
                for (k, row) in models.iter_mut().enumerate() {
                    for (l, slot) in row.iter_mut().enumerate() {
                        *slot = &files[12 + k * 4 + l];
                    }
                }
                renderer.jets.load_traffic(gpu, &guns_render::jets::TrafficFiles {
                    models,
                    color: &files[10],
                    detail: &files[11],
                }).map_err(|e| format!("the traffic vehicles: {e}"))
            }
            (of, files) => Err(format!("{} files for the {of:?}", files.len())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_skin_is_a_colour_and_its_own_detail() {
        for of in Craft::LATER {
            let names = of.files();
            for &(color, detail) in of.skins() {
                let family = names[detail].trim_end_matches("_detail.webp");
                assert!(names[color].starts_with(family) && names[color].ends_with("_color.webp"));
            }
        }
    }

    #[test]
    fn they_can_all_be_read_and_prepared() {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets");
        for of in Craft::LATER {
            let all = CraftAssets::read(of, folder.as_ref()).unwrap().prepared().unwrap();
            for &(color, detail) in of.skins() {
                assert!(flat::is_flat(&all.files[color]) && flat::is_flat(&all.files[detail]));
            }
        }
    }
}
