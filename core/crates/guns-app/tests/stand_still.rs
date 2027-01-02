//! Two people who have stopped walking on the ramp stand where they stopped, to the last digit, for as long as nobody touches
//! anything: what they come back to from a trip is compared with it.

use guns_app::Terrain;
use guns_core::{Device, DeviceInput, Held, V3, button};
use guns_render::guns_world::{Ground, Pack, roads::Roads, towns::Towns};
use std::sync::Arc;

fn alaska() -> Terrain {
    let read = |name: &str| std::fs::read(format!("{}/../../assets/world/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let ground = Arc::new(Ground::read(&Pack::open(&read("alaska.gwp")).unwrap()).unwrap());
    let towns = Arc::new(Towns::read(&read("alaska.gwt")).unwrap());
    Terrain::new(ground, Some(towns)).with_roads(Some(Arc::new(Roads::read(&read("alaska.gwr")).unwrap())))
}

/// The ramp with two people on it: what each pushes at a picture, and where both are after each.
fn ramp(pictures: u32, push: impl Fn(u32) -> [[f32; 2]; 2]) -> Vec<[V3; 2]> {
    let mut app = guns_app::App::new(Box::new(alaska()), b"", false);
    app.set_far(true);
    app.open_base();
    let mut places = Vec::new();
    for picture in 0..pictures {
        let left = push(picture);
        let pads = [0, 1].map(|i| {
            let pressed = if i == 1 && picture == 12 { button::A } else { 0 };
            let input = DeviceInput { device: Device::Pad as u32, pads: 2, left: left[i], pressed, ..Default::default() };
            Held { id: i as u32 + 1, model: i as u32 + 3, input }
        });
        app.advance_all(f64::from(picture) / 60.0, &pads);
        if let [a, b] = app.driving().unwrap().positions()[..] { places.push([a, b]); }
    }
    assert!(places.len() as u32 > pictures - 20, "both are on the ramp");
    places
}

#[test]
fn walkers_who_stopped_keep_their_places() {
    let places = ramp(600, |picture| match picture {
        // The one who plays is the one whose stick moves first.
        0..10 => [[0.22, 0.0], [0.0; 2]],
        30..54 => [[0.0, 1.0], [0.0, -1.0]],
        _ => [[0.0; 2]; 2],
    });
    let (first, last) = (places[0], *places.last().unwrap());
    for seat in 0..2 {
        assert!((last[seat] - first[seat]).length() > 0.4, "walker {seat} walked");
    }
    // Let go at picture 54: at rest within half a second.
    for now in &places[places.len() - 510..] {
        assert_eq!(*now, last);
    }
}

#[test]
fn a_worn_stick_moves_nobody() {
    let places = ramp(300, |_| [[0.22, 0.0], [0.0, -0.2]]);
    for now in &places {
        assert_eq!(*now, places[0]);
    }
}
