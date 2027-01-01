//! What stands about at Elmendorf that the towns file has no word for. Masts, holding points and paving are where the
//! public map has them; which aircraft are parked where is invented.

use guns_core::JetKind;

/// Free Drive on the disused runway. The apron mast feet, car obstacles and light all share these positions.
pub const STRIP_START: f64 = 540.;
pub fn strip_masts() -> [guns_core::V3;5] {
    let r = crate::maps::ALASKA.runways.iter().find(|r| r.closed && r.paving == crate::Paving::Paved).unwrap();
    [(7.,-14.5),(30.,14.5),(145.,-14.5),(275.,14.5),(406.,-14.5)]
        .map(|(along,side)| r.point(STRIP_START+along,side)+guns_core::V3::UP*crate::roads::PAVING)
}

/// Leave the same opening in the drawn and physical fence on the south approach to the closed strip.
pub fn strip_gate([east,north]: [f64;2]) -> bool {
    (east+34561.).abs() < 9. && (north+7692.).abs() < 5.
}

/// Scoring rectangle for the two-lane kart and RC gates, in metres.
pub const GATE_HALF_WIDTH: f64 = 6.;
pub const GATE_DEPTH: f64 = 1.;

/// Metres east and north on the Pacific map, at the south end of the Vegas field.
pub const VEGAS_RC_START: [f64; 2] = [51_500., -22_840.];

pub fn rc_start(map: &crate::Map) -> Option<[f64; 2]> {
    if *map == crate::maps::PACIFIC { Some(VEGAS_RC_START) }
    else if *map == crate::maps::ALASKA { Some(RC_START) }
    else { None }
}

/// Alaska closed strip, in metres.
pub const RC_START: [f64; 2] = [-34551., -7310.];
/// Local metres on either map, shared by the timer and the paint.
pub const RC_GATES: [[f64; 2]; 4] = [[0., 0.], [0., 32.], [7., 68.], [-4., 110.]];

/// An aircraft left standing: what, where, east and north, and the compass heading of its nose, degrees.
#[derive(Clone, Copy, Debug)]
pub struct Parked {
    pub kind: JetKind,
    pub at: [f64; 2],
    pub heading_deg: f64,
}

const fn parked(kind: JetKind, east: f64, north: f64, heading_deg: f64) -> Parked {
    Parked { kind, at: [east, north], heading_deg }
}

/// The place in the row of fighters that is kept for whoever lands here: east and north, and the heading of the nose, degrees.
pub const OWN: ([f64; 2], f64) = ([-36_442.0, -6_764.0], 268.0);

/// Beside the way out from the stand, and along the long ramp.
pub const PARKED: [Parked; 18] = [
    parked(JetKind::F22, -36_533.0, -6_704.0, 88.0),
    parked(JetKind::F22, -36_534.0, -6_728.0, 88.0),
    parked(JetKind::F22, -36_535.0, -6_752.0, 88.0),
    parked(JetKind::F22, -36_536.0, -6_776.0, 88.0),
    parked(JetKind::F22, -36_440.0, -6_716.0, 268.0),
    parked(JetKind::F22, -36_441.0, -6_740.0, 268.0),
    parked(JetKind::F22, -36_443.0, -6_788.0, 268.0),
    parked(JetKind::Airlifter, -35_410.0, -6_476.0, 0.0),
    parked(JetKind::Airlifter, -35_350.0, -6_476.0, 0.0),
    parked(JetKind::Airlifter, -35_290.0, -6_476.0, 0.0),
    parked(JetKind::Airlifter, -35_170.0, -6_476.0, 0.0),
    parked(JetKind::Airlifter, -35_110.0, -6_476.0, 0.0),
    parked(JetKind::Tanker, -35_045.0, -6_474.0, 0.0),
    parked(JetKind::Tanker, -34_990.0, -6_474.0, 0.0),
    parked(JetKind::Radar, -34_925.0, -6_474.0, 0.0),
    parked(JetKind::Radar, -34_872.0, -6_474.0, 0.0),
    // North edge of the motor pool. Angle the noses towards the aisle,
    // keeping the westbound drive clear of wings and ladders.
    parked(JetKind::F22, -35_256.0, -6_422.0, 155.0),
    parked(JetKind::F22, -35_280.0, -6_422.0, 155.0),
];

/// Height of an aircraft's middle over the ground it stands on, metres.
pub fn standing(kind: JetKind) -> f64 {
    match kind {
        JetKind::Airlifter => 4.75,
        JetKind::Tanker => 5.35,
        JetKind::Radar => 4.75,
        _ => 1.95,
    }
}

/// Tall lamps over the ramps.
pub const MASTS: [[f64; 2]; 34] = [
    [-36_510.0, -6_094.0], [-36_395.0, -6_075.0], [-36_348.0, -6_067.0], [-36_108.0, -6_027.0], [-35_237.0, -5_419.0], [-35_205.0, -5_493.0],
    [-35_203.0, -5_595.0], [-35_188.0, -5_373.0], [-35_233.0, -5_703.0], [-34_915.0, -5_317.0], [-34_947.0, -5_538.0], [-34_949.0, -5_783.0],
    [-34_091.0, -5_385.0], [-34_201.0, -5_360.0], [-34_046.0, -5_703.0], [-34_097.0, -5_691.0], [-34_148.0, -5_678.0], [-34_210.0, -5_706.0],
    [-34_009.0, -5_649.0], [-33_849.0, -5_026.0], [-33_969.0, -4_963.0], [-33_776.0, -5_136.0], [-34_012.0, -5_579.0], [-33_974.0, -5_543.0],
    [-33_965.0, -5_500.0], [-33_950.0, -5_423.0], [-33_988.0, -5_459.0], [-33_960.0, -5_396.0], [-36_984.0, -7_067.0], [-37_152.0, -7_093.0],
    [-37_397.0, -7_131.0], [-37_494.0, -7_149.0], [-34_122.0, -5_684.0], [-34_174.0, -5_672.0],
];

/// Where a jet waits before the runway. The last is the one everybody uses on the way out to 06.
pub const HOLDS: [[f64; 2]; 6] =
    [[-35_608.0, -6_427.0], [-35_968.0, -6_487.0], [-36_463.0, -6_570.0], [-35_133.0, -6_348.0], [-34_781.0, -6_315.0], [-37_233.4, -6_745.0]];

/// The building on the flight line that the control tower stands on.
pub const TOWER: [f64; 2] = [-34_900.0, -6_572.0];

/// How far from the middle of the field any of it is looked for.
pub const MIDDLE: [f64; 2] = [-35_600.0, -6_400.0];
pub const REACH: f64 = 2_900.0;
