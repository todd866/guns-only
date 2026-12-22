//! The photograph mission, flown over the real valley through the same controls as a person has.

use guns_app::scripted::{Player, Skill, fly};
use guns_app::{App, Page};
use guns_core::Device;
use guns_render::guns_world::{Ground, Pack};
use std::sync::{Arc, OnceLock};

fn ground() -> Arc<Ground> {
    static GROUND: OnceLock<Arc<Ground>> = OnceLock::new();
    GROUND
        .get_or_init(|| {
            let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/world/world.gwp")).unwrap();
            Arc::new(Ground::read(&Pack::open(&bytes).unwrap()).unwrap())
        })
        .clone()
}

#[test]
fn every_kind_of_player_finishes_on_every_device_and_better_ones_do_better() {
    for device in [Device::Keyboard, Device::Pad, Device::Remote] {
        let mut scores = Vec::new();
        for skill in Skill::ALL {
            let mut app = App::new(Box::new(ground()), b"begun yes\nmet speed height ring compass power ground load runway ladder\nview chase", false);
            let mut lowest = f64::MAX;
            let mut caught = 0;
            let done = fly(&mut app, &mut Player::new(device, skill), 6.0, |a| {
                lowest = lowest.min(a.frame().player.agl);
                caught += usize::from(a.frame().gcas.flying && a.page() == Page::Flying);
            });
            let r = app.record().unwrap().clone();
            println!("{device:?} {skill:?}: {:.0} {:?} medal {} crashes {} lowest {lowest:.0} nearest {:.0} caught {:.1} s", r.score, r.photos.iter().map(|p| p.round()).collect::<Vec<_>>(), r.medal, r.crashes, r.nearest, caught as f64 / 60.0);
            for p in &app.run().unwrap().photos {
                println!("     {:5.1} {:4.0} m top {:.2} fill {:.2} whole {:.1} | {} {:?}", p.score, p.sight.away, p.sight.top, p.sight.fill, p.sight.whole, p.caption.text, p.facts);
            }
            assert!(done, "{device:?} {skill:?} never finished");
            scores.push(r.score);
        }
        assert!(scores.windows(2).all(|w| w[1] >= w[0] - 4.0), "{device:?} {scores:?}");
    }
}
