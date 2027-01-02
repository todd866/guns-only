//! The fire station beside the street near the start of Free Drive: two tall doors,
//! a hose-drying tower, a ringing bell, a hydrant, and the lime-yellow engine standing outside.
//!
//! All terrain, road and hydrant lookups happen once in [`Station::lay`] and are kept in memory.

use crate::land::Land;
use crate::wheels::under::Solid;
use guns_core::math::{PI, sin_cos, sq};
use guns_core::{Quat, V3, v3};
use guns_render::guns_life::{Body, Shape};
use guns_render::guns_world::maps;
use guns_render::guns_world::roads::Kind;
use guns_render::land::Kept;

/// Station building centre on open ground beside the street ~270 m from Free Drive departure.
/// The street runs along heading -1.56 rad (westbound) to the south of the station; the doors
/// face south-southeast toward the street (heading PI - 0.01 -> ~3.13 rad, facing the road).
pub const AT: [f64; 2] = [-36_583.5, -24_890.3];
/// Heading the station front doors face (toward the street).
pub const HEADING: f64 = 3.13;
/// Radius around the station apron that counts as having visited / refills the tank.
pub const APRON_RADIUS: f64 = 24.0;
/// How far the bank round the apron reaches out from its edge, metres.
pub const APRON_BANK: f64 = 1.8;
/// Depth of the packed embankment skirt below the station origin, metres.
pub const APRON_DROP: f64 = 3.2;
/// Radius around any cached street hydrant that refills the tank.
pub const HYDRANT_RADIUS: f64 = 15.0;

#[derive(Clone, Debug, Default)]
pub struct Station {
    pub present: bool,
    pub at: V3,
    pub heading: f64,
    /// Where the fire engine stands outside on the apron (east, north, heading).
    pub engine_at: [f64; 2],
    pub engine_heading: f64,
    /// Solid collision footprints for the hall and hose tower (apron stays clear).
    pub solids: Vec<Solid>,
    /// Cached street hydrant positions (computed once at startup from the road graph).
    pub hydrants: Vec<[f64; 2]>,
}

impl Station {
    /// Survey the station site and nearby hydrants once for the current map.
    pub fn lay(land: &dyn Land) -> Station {
        if *land.map() != maps::ALASKA {
            return Station::default();
        }
        let mut center = AT;
        let mut heading = HEADING;
        let mut hydrants: Vec<[f64; 2]> = Vec::new();

        if let Some(built) = land.built() {
            let roads = &built.roads;
            // Face the nearest drivable street squarely and set the hall back 15 m from its centreline
            // so the concrete apron meets the kerb cleanly with room for the parked engine outside.
            if let Some(spot) = roads.nearest_drivable(AT, 0.0, 120.0) {
                let (road_pt, road_hdg) = roads.along(spot.way, spot.along);
                let to_site = [AT[0] - road_pt[0], AT[1] - road_pt[1]];
                let (rs, rc) = sin_cos(road_hdg);
                // Unit vector pointing perpendicular from the street toward our open ground side.
                let right = [rc, -rs];
                let side = if to_site[0] * right[0] + to_site[1] * right[1] >= 0.0 { 1.0 } else { -1.0 };
                let away = [right[0] * side, right[1] * side];
                let setback = built.roads.ways[spot.way].width * 0.5 + 17.5;
                center = [road_pt[0] + away[0] * setback, road_pt[1] + away[1] * setback];
                // Doors face back toward the street (-away).
                heading = guns_core::math::atan2(-away[0], -away[1]);
            }

            // Mirror neighbourhood.rs hydrant placement around south Anchorage & the fire corridor once.
            let near_corridor = |p: [f64; 2]| sq(p[0] + 36_650.0) + sq(p[1] + 25_200.0) < sq(2_200.0);
            for (n, node) in roads.nodes.iter().enumerate() {
                if !near_corridor(node.at) {
                    continue;
                }
                let urban: Vec<usize> = roads
                    .at(n)
                    .iter()
                    .map(|&w| w as usize)
                    .filter(|&w| {
                        matches!(
                            roads.ways[w].kind,
                            Kind::Street | Kind::Tertiary | Kind::Secondary | Kind::Primary
                        )
                    })
                    .collect();
                if urban.len() < 2 {
                    continue;
                }
                if hydrants.iter().any(|h| sq(h[0] - node.at[0]) + sq(h[1] - node.at[1]) < sq(95.0)) {
                    continue;
                }
                let widest = urban.iter().map(|&w| roads.ways[w].width).fold(0.0f64, f64::max);
                let w = urban[0];
                let way = &roads.ways[w];
                if way.length < 18.0 {
                    continue;
                }
                let from_here = way.from == n;
                let hyd_d = (widest * 0.5 + 6.5).min(way.length * 0.45);
                let along = if from_here { hyd_d } else { way.length - hyd_d };
                let (hpt, hdg) = roads.along(w, along);
                let away_hdg = if from_here { hdg } else { hdg + PI };
                let (s, c) = sin_cos(away_hdg);
                let off = way.width * 0.5 + 1.8;
                hydrants.push([hpt[0] + c * off, hpt[1] - s * off]);
            }
        }

        let (s, c) = sin_cos(heading);
        let fwd = |along: f64, right: f64| [center[0] + s * along + c * right, center[1] + c * along - s * right];
        let y = land.height(center[0], center[1]);

        // Station apron hydrant at local (+8.4 right, +8.2 forward)
        hydrants.push(fwd(8.2, 8.4));

        // Park the lime-yellow engine outside in front of the left bay, facing out toward the street,
        // with its 4.95 m tail cleanly clear of the +7.0 m front bay wall and tyres riding flush on the apron.
        let engine_at = fwd(13.2, -3.5);
        let engine_heading = heading;

        // Building footprint solid (main hall + tower), leaving the concrete apron (+7..+12.2) open.
        let tower_at = fwd(-4.8, 7.4);
        let solids = vec![
            Solid {
                at: center,
                heading,
                half: [7.8, 7.0],
                top: y + 9.0,
                vel: V3::ZERO,
                who: 0,
            },
            Solid {
                at: tower_at,
                heading,
                half: [2.1, 2.1],
                top: y + 15.5,
                vel: V3::ZERO,
                who: 0,
            },
        ];

        Station {
            present: true,
            at: v3(center[0], y, center[1]),
            heading,
            engine_at,
            engine_heading,
            solids,
            hydrants,
        }
    }

    /// The hall, its tower and its apron with the bank round it, which nothing may grow through or within 2 m of.
    pub fn kept(&self) -> Option<Kept> {
        if !self.present { return None; }
        let (s, c) = sin_cos(self.heading);
        // The apron runs from 7.8 m behind the middle to 12.2 m in front of it, 9.2 m to each side (hose tower
        // reaches 9.4 m right), and its embankment another `APRON_BANK` m out.
        let middle = [self.at.x + s * 2.2, self.at.z + c * 2.2];
        Some(Kept { middle, heading: self.heading, half: [10.0 + APRON_BANK, 9.4 + APRON_BANK] })
    }

    /// True when `[e, n]` is on the station apron or close enough to a hydrant to refill.
    pub fn near_water(&self, at: [f64; 2]) -> bool {
        if !self.present {
            return false;
        }
        if sq(at[0] - self.at.x) + sq(at[1] - self.at.z) <= sq(APRON_RADIUS) {
            return true;
        }
        self.hydrants.iter().any(|h| sq(at[0] - h[0]) + sq(at[1] - h[1]) <= sq(HYDRANT_RADIUS))
    }

    /// True when `[e, n]` is close enough to the station to count as having visited it.
    pub fn visited(&self, at: [f64; 2]) -> bool {
        self.present && sq(at[0] - self.at.x) + sq(at[1] - self.at.z) <= sq(APRON_RADIUS + 6.0)
    }

    /// Station building and swinging brass alarm bell bodies when within draw range of `eye`.
    pub fn draw(&self, eye: V3, bell_time: f64, ringing: bool, lamps: f32, out: &mut Vec<Body>) {
        if !self.present || (self.at - eye).length_sq() > sq(650.0) {
            return;
        }
        let turn = Quat::from_heading_pitch_bank(self.heading, 0.0, 0.0);
        out.push(Body {
            shape: Shape::FireStation,
            at: self.at,
            turn,
            scale: 1.0,
            tint: [1.0; 3],
            pose: [0.0, 0.0, 0.0, lamps],
            vel: V3::ZERO,
        });
        let swing = if ringing { sin_cos(bell_time * 16.0).0 * 0.42 } else { 0.0 };
        let bell_at = self.at + turn.rotate(v3(0.0, 7.62, 7.48));
        let bell_turn = turn * Quat::from_axis_angle(V3::RIGHT, swing);
        out.push(Body {
            shape: Shape::FireBell,
            at: bell_at,
            turn: bell_turn,
            scale: 1.0,
            tint: [1.0; 3],
            pose: [0.0; 4],
            vel: V3::ZERO,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Terrain;
    use guns_render::guns_world::{Ground, Pack, roads::Roads, towns::Towns};
    use guns_render::land::KEPT_OFF;
    use std::sync::Arc;

    #[test]
    fn no_apron_corner_hangs_in_the_air_and_nothing_grows_within_two_metres_of_the_concrete() {
        let read = |name: &str| {
            std::fs::read(format!("{}/../../assets/world/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
        };
        let ground = Arc::new(Ground::read(&Pack::open(&read("alaska.gwp")).unwrap()).unwrap());
        let towns = Arc::new(Towns::read(&read("alaska.gwt")).unwrap());
        let land = Terrain::new(ground, Some(towns))
            .with_roads(Some(Arc::new(Roads::read(&read("alaska.gwr")).unwrap())));
        let st = Station::lay(&land);
        assert!(st.present);
        let kept = st.kept().expect("station kept yard");
        let (s, c) = sin_cos(st.heading);
        let world = |al: f64, ac: f64| [st.at.x + s * al + c * ac, st.at.z + c * al - s * ac];

        // Every point around the concrete apron and its embankment foot meets or goes below real ground.
        for &(al, ac) in &[
            (-7.8, -9.2), (12.2, -9.2), (12.2, 9.2), (-7.8, 9.2),
            (-7.8 - APRON_BANK, -9.2 - APRON_BANK), (12.2 + APRON_BANK, -9.2 - APRON_BANK),
            (12.2 + APRON_BANK, 9.2 + APRON_BANK), (-7.8 - APRON_BANK, 9.2 + APRON_BANK),
        ] {
            let p = world(al, ac);
            let ground = land.height(p[0], p[1]);
            let skirt_foot = st.at.y - APRON_DROP;
            assert!(
                skirt_foot <= ground,
                "apron corner ({al:.1}, {ac:.1}) skirt foot {skirt_foot:.2} hangs above ground {ground:.2}"
            );
            // Front apron corners stay flush with or gently above terrain so tyres never sink into concrete.
            if (7.0..=12.21).contains(&al) && ac.abs() <= 9.21 {
                assert!(
                    st.at.y + 0.08 >= ground - 0.15 && st.at.y - 0.15 <= ground + 0.15,
                    "front apron corner ({al:.1}, {ac:.1}) at {:.2} mismatches ground {ground:.2}",
                    st.at.y
                );
            }
        }
        // Every point within 2 m of the concrete slab and hose tower is kept clear of trees and grass.
        for al in [-9.8, -7.8, 2.2, 12.2, 14.2] {
            for ac in [-11.2, -9.2, 0.0, 9.2, 11.4] {
                assert!(
                    kept.holds(world(al, ac), KEPT_OFF),
                    "point ({al}, {ac}) within 2 m of concrete must be kept clear"
                );
            }
        }
    }
}
