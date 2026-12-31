//! Road access and circulation at fuel stops.
/// An own-brand Alaskan fuel & wash stop (zero real brands).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FuelStop {
    pub id: &'static str,
    pub name: &'static str,
    pub at: [f64; 2],
    /// Shoulder side offset direction, degrees (heading of the road beside it).
    pub heading_deg: f64,
    pub km: f64,
    /// Distance from the map anchor to the centre of the driveways.
    pub along: f64,
}

pub const FUEL_STOPS: [FuelStop; 4] = [
    FuelStop { id: "south-bay", name: "SOUTH BAY FUEL", at: [-36_842.0, -24_972.0], heading_deg: 165.0, along: 32., km: 15.3 },
    FuelStop { id: "indian-pump", name: "INDIAN CREEK PUMP", at: [-19_233.0, -36_052.0], heading_deg: 99.0, along: 0., km: 39.4 },
    FuelStop { id: "alder-svc", name: "ALDER VALLEY SERVICE", at: [-879.38, -41_155.96], heading_deg: 28., along: 0., km: 60.8 },
    FuelStop { id: "glacier-fork", name: "GLACIER FORK FUEL", at: [8_951.48, -54_070.75], heading_deg: 172.2, along: 0., km: 78.8 },
];

include!("forecourt.rs");

/// The same survey frame anchors mesh vertices, tyre queries and props.
#[derive(Clone, Copy)]
pub struct Frame {
    at: [f64; 2],
    s: f64,
    c: f64,
}

impl Frame {
    pub fn new(at: [f64; 2], heading_deg: f64) -> Self {
        let (s, c) = guns_core::math::sin_cos(guns_core::units::deg(heading_deg));
        Self { at, s, c }
    }

    pub fn point(self, right: f64, forward: f64) -> [f64; 2] {
        [self.at[0] + self.c * right + self.s * forward, self.at[1] - self.s * right + self.c * forward]
    }

    pub fn local(self, p: [f64; 2]) -> [f64; 2] {
        let (x, z) = (p[0] - self.at[0], p[1] - self.at[1]);
        [x * self.c - z * self.s, x * self.s + z * self.c]
    }
}

impl FuelStop {
    pub fn point(self, right: f64, forward: f64) -> [f64; 2] {
        Frame::new(self.at, self.heading_deg).point(right, forward + self.along)
    }

    pub fn local(self, p: [f64; 2]) -> [f64; 2] {
        let [x, z] = Frame::new(self.at, self.heading_deg).local(p);
        [x, z - self.along]
    }

    pub fn island(self) -> [f64; 2] {
        self.point(PUMP, 0.)
    }

    pub fn tanker(self) -> [f64; 2] {
        self.point(TANKER, 0.)
    }

    /// Approach from the highway on the near side. If already on the
    /// far side, never direct the car back through the concrete island.
    pub fn service_point(self, p: [f64; 2]) -> [f64; 2] {
        let side = if self.local(p)[0] > PUMP { 1. } else { -1. };
        self.point(PUMP + side * LANE_OFFSET, 0.)
    }

    pub fn paved(self, p: [f64; 2]) -> bool {
        let [x, z] = self.local(p);
        PATCHES.iter().any(|patch| {
            let [left, right, low, high, rise] = patch.map(f64::from);
            (left..=right).contains(&x) && (low..=high).contains(&(z - rise * x))
        })
    }

    /// A car must be in a pump bay, clear of the through road and tanker.
    pub fn in_bay(self, p: [f64; 2]) -> bool {
        let [x, z] = self.local(p);
        let across = ((x - PUMP).abs() - LANE_OFFSET).abs();
        // Survey point round trips can land a few picometres beyond a line.
        across <= BAY[0] + 1e-8 && z.abs() <= BAY[1] + 1e-8
    }
}

#[test]
fn station_connections() {
    let roads =
        crate::roads::Roads::read(&std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/world/alaska.gwr")).unwrap())
            .unwrap();
    for f in FUEL_STOPS {
        let h = guns_core::units::deg(f.heading_deg);
        for sign in [-1., 1.] {
            let p = f.point(0., sign * 22.);
            let spot = roads.nearest_drivable(p, h, 8.).expect(f.name);
            assert!(spot.distance < spot.width * 0.5 && (spot.heading - h).abs() < 0.24, "{} {:?}", f.name, spot);
            for step in 1..=100 {
                let x = step as f64 / 10.;
                for d in [-3., 0., 3.] {
                    assert!(f.paved(f.point(x, sign * (22. - x) + d)), "{} {x} {d}", f.name);
                }
            }
        }
        assert!(!f.in_bay(f.point(2., 0.)));
        assert!(f.in_bay(f.point(13., 0.)));
    }
}

#[test]
fn keep_buildings_clear_of_pumps_and_both_driveways() {
    let towns =
        crate::towns::Towns::read(&std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/world/alaska.gwt")).unwrap())
            .unwrap();
    for f in FUEL_STOPS {
        for building in towns.near(f.island(), 200.) {
            let [x, z] = f.local(building.at.map(f64::from));
            // Bound the entire rotated building using its half diagonal.
            let r = 0.5 * f64::from(building.width.hypot(building.length));
            for patch in PATCHES {
                let [left, right, low, high, rise] = patch.map(f64::from);
                let a = z - rise * x;
                let margin = r * (1. + rise * rise).sqrt();
                assert!(
                    x + r < left || x - r > right || a + margin < low || a - margin > high,
                    "{} obstructed at {x},{z} by {building:?}",
                    f.name
                );
            }
        }
    }
}

#[test]
fn both_bays_follow_the_survey_at_each_stop() {
    for f in FUEL_STOPS {
        for side in [-1., 1.] {
            let lane = PUMP + side * LANE_OFFSET;
            for (dx, z, inside) in [(0.,0.,true), (-1.,6.,true), (1.,-6.,true),
                                     (1.001,0.,false), (-1.001,0.,false), (0.,6.001,false)] {
                let p = f.point(lane + dx, z);
                assert_eq!(f.in_bay(p), inside, "{} {lane} {dx} {z}", f.name);
                assert_eq!(f.service_point(p), f.point(lane,0.));
            }
        }
        assert!(!f.in_bay(f.tanker()) && !f.in_bay(f.island()));
        assert_eq!(f.service_point(f.at), f.point(13.,0.));
    }
}
