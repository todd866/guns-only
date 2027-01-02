//! Every house that can burn stands on what one sees there, with its door a step over the snow in front of it.

use guns_app::Terrain;
use guns_app::blaze::{Blaze, Site, hillside};
use guns_render::guns_life::fire::{Air, Tuning};
use guns_render::guns_world::{Ground, Pack, roads::Roads, towns::Towns};
use guns_app::Land;
use std::sync::Arc;

fn alaska() -> Terrain {
    let read = |name: &str| std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/world").join(name)).unwrap();
    let ground = Arc::new(Ground::read(&Pack::open(&read("alaska.gwp")).unwrap()).unwrap());
    let towns = Arc::new(Towns::read(&read("alaska.gwt")).unwrap());
    Terrain::new(ground, Some(towns)).with_roads(Some(Arc::new(Roads::read(&read("alaska.gwr")).unwrap())))
}

#[test]
fn the_door_of_every_house_that_can_burn_is_a_step_over_the_snow() {
    let land = alaska();
    let winter = Air { wind: guns_core::v3(2.0, 0.0, 1.0), cold: -7.0, drought: 0.3 };
    let mut seen = 0;
    for (site, air) in [(Site::Shed, winter), (Site::Hillside, hillside::air())] {
        let blaze = Blaze::begin(site, 7, &land, air, Tuning::default());
        for h in blaze.fire.houses() {
            let sill = h.door();
            let step = sill + h.across();
            let snow = land.height(step.x, step.z);
            let over = sill.y - snow;
            println!("{site:?}: house at {:.0} {:.0}, sill {over:.2} m over the snow in front of its door", h.at.x, h.at.z);
            assert!((0.0..=0.6).contains(&over), "{site:?}: the sill stands {over:.2} m over the snow");
            // Nothing of it is buried deeper than a cellar's worth at any corner.
            let (hl, hw) = (h.length * 0.5, h.width * 0.5);
            for (a, b) in [(-hl, -hw), (hl, -hw), (-hl, hw), (hl, hw)] {
                let p = h.place(a, b, 0.0);
                let buried = land.height(p.x, p.z) - h.at.y;
                assert!(buried < 1.2, "{site:?}: a corner is {buried:.2} m under the snow");
            }
            seen += 1;
        }
    }
    assert!(seen >= 2, "there are houses to look at");
}
