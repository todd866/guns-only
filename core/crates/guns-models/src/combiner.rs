//! The cockpit's glass and its projector, in metres from the design eye.
use guns_core::{V3, v3};

/// Matches loc_eye on the F-15EX exterior.
pub const EYE: V3 = v3(0., 1.16, 3.05);

/// The four clear corners, inside both rails. Upper pair first. The same wide glass for both jets: figures on a narrower one
/// cannot be read across a room.
pub const APERTURE: [V3; 4] =
    [v3(-0.164, 0.078, 0.538), v3(0.164, 0.078, 0.538), v3(-0.139, -0.155, 0.604), v3(0.139, -0.155, 0.604)];

#[test]
fn the_eye_is_where_the_exterior_has_it() {
    let exterior = crate::Model::read(include_bytes!("../../../assets/models/f15_lod0.glb")).unwrap();
    assert!((exterior.locator("loc_eye").unwrap() - EYE).length() < 1e-6);
}
