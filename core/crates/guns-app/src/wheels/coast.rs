//! A stop is a neighbourhood on the compressed map. The packed road is the authority
//! for the lane and heading, even when the terrain generator moves a town ashore.
use super::{Wheels, highway};
use crate::land::Land;
use guns_core::math::atan2;
use guns_render::guns_world::{base::VEGAS_RC_START, maps};

#[derive(Clone, Copy, Debug)]
pub struct Stop {
    pub name: &'static str,
    pub at: [f64; 2],
}

pub fn stops() -> impl Iterator<Item = Stop> {
    // Junctions after the terrain builder moves coastal towns ashore. Keep
    // this order stable for discovery bits. The survey checks the packed nodes.
    [
        ("Arctic shore", [-53000.,53000.]),
        ("Hatcher Pass", [-41400.,48600.]),
        ("Anchorage", [-35000.,34000.]),
        ("Turnagain Arm", [-18760.,31440.]),
        ("Inside Passage", [-19080.,20600.]),
        ("Vancouver", [-5000.,17000.]),
        ("Seattle", [-2120.,5480.]),
        ("Oregon dunes", [9000.,760.]),
        ("Redwood coast", [11620.,-8760.]),
        ("San Francisco", [27380.,-16880.]),
        ("Big Sur", [33000.,-29280.]),
        ("Los Angeles", [43500.,-36000.]),
        ("Las Vegas", [51500.,-23000.]),
        ("Baja beach", [51980.,-44500.]),
    ].into_iter().map(|(name,at)| Stop { name,at })
}

// The road builder can shift a settlement several kilometres to dry ground.
// Resolve each discovery circle once per drive, retaining the save bit order.
pub(super) fn arrivals(land: &dyn Land) -> Vec<[f64;2]> {
    stops().take(32).map(|place| {
        place.lane(place, land).map_or(place.at, |(at,_)| at)
    }).collect()
}

impl Stop {
    pub fn lane(self, toward: Stop, land: &dyn Land) -> Option<([f64;2], f64)> {
        if *land.map() != maps::PACIFIC { return None; }
        let heading = if toward.at == self.at { 0. } else {
            atan2(toward.at[0]-self.at[0], toward.at[1]-self.at[1])
        };
        let spot = land.built()?.roads.nearest_drivable(self.at, heading, 5500.)?;
        (spot.distance <= 5500.).then_some((spot.at, spot.heading))
    }
}

pub(super) fn departure(land: &dyn Land) -> ([f64;2], f64) {
    // Leave the highway junction clear. The driveway runs north to the RC paddock.
    let at = [VEGAS_RC_START[0], VEGAS_RC_START[1]-110.];
    highway::snap_to_road(at, 0., land).map_or((at,0.), |(p,h,_)| (p,h))
}

impl Wheels {
    pub fn coast_path(&self) -> Option<&[[f64;2]]> {
        if *self.explore.region != maps::PACIFIC { return None; }
        self.explore.navigation.as_ref().map(|nav| nav.path.as_ref())
    }

    /// Begin on a road pointed towards the chosen destination. Refuse a broken
    /// connection rather than drawing a straight line across a ferry crossing.
    pub fn coast_trip(land: &dyn Land, from: Stop, to: Stop) -> Option<Self> {
        let (at, _) = from.lane(to, land)?;
        let (end, _) = to.lane(from, land)?;
        let nav = super::navigation::Navigation::departure_lane(&land.built()?.roads, at, end)?;
        let (at, heading) = (nav.path[0], nav.heading());
        let mut w = Self::depart_from(land, None, super::Which::Truck, at, heading);
        w.explore.navigation = Some(nav);
        Some(w)
    }
}

/// Use the same 7.2 m bays and gutter as made.wgsl. Build once from the
/// packed roads so both panes and collision queries use the same cars.
pub(crate) fn curbside(land: &dyn Land) -> Vec<(guns_render::guns_life::Body, super::under::Solid)> {
    use guns_core::{Quat, Rng, V3, v3};
    use guns_render::{guns_life::{Body,Shape}, guns_world::roads::Kind};
    use super::under::{Near,Solid};
    const PAINTS: [[f32;3];8] = [
        [0.71,0.68,0.59],[0.032,0.058,0.085],[0.39,0.45,0.49],[0.45,0.025,0.012],
        [0.015,0.13,0.21],[0.12,0.105,0.089],[0.75,0.76,0.74],[0.055,0.18,0.14],
    ];
    let mut out = Vec::new();
    let Some(built) = land.built() else { return out };
    let roads = &built.roads;
    let mut near = Near::default();
    for (id,w) in roads.ways.iter().enumerate() {
        if w.kind != Kind::Street || w.lanes != 2 || w.one_way || w.bridge || w.tunnel
            || w.width*0.5 - w.lane_spacing() < 4.7 { continue; }
        let [first,last] = roads.paint_limits(id);
        for slot in 1..=(w.length/7.2) as usize {
            let along = slot as f64 * 7.2;
            if along < first+7.2 || along > last-7.2 { continue; }
            let ([x,z],heading) = roads.along(id,along);
            let axis = V3::from_heading(heading,0.);
            for hand in [-1.,1.] {
                let forward = axis*hand;
                let right = V3::UP.cross(forward);
                let centre = v3(x,0.,z) + right*(w.width*0.5-1.30-1.275);
                let mut rng = Rng::stream(centre.x.round().to_bits(),"curb",centre.z.round().to_bits());
                if !rng.chance(0.43) { continue; }
                let p = centre + forward*rng.range(-0.32,0.32) + right*rng.range(-0.09,0.09);
                let at = [p.x,p.z];
                if roads.near(at,16.).iter().any(|&o| o!=id && roads.away(o,at)<roads.ways[o].width*0.5+4.) { continue; }
                let (shape,axle,base,half,height) = if rng.chance(0.27) {
                    (Shape::Pickup,1.65,3.60,[1.,2.87],1.91)
                } else {
                    (Shape::Car,1.30,2.70,[0.90,2.21],1.48)
                };
                near.look(p,land);
                let surface = |v: V3| near.footing([v.x,v.z],land.height(v.x,v.z),land,None);
                let rear = p-forward*axle;
                let back = surface(rear);
                let front = surface(rear+forward*base);
                let turn = Quat::look((forward*base + V3::UP*(front.height-back.height)).unit(),back.normal+front.normal);
                let tint = PAINTS[rng.below(PAINTS.len() as u32) as usize];
                let body = Body { shape, at: rear + V3::UP*back.height, turn, tint, scale:1., pose:[0.;4], vel:V3::ZERO };
                let solid = Solid { at, heading:forward.heading(), half, top: back.height.max(front.height)+height, vel:V3::ZERO, who:2 };
                out.push((body,solid));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::save::DriveSave;
    struct Desert;
    impl Land for Desert {
        fn map(&self) -> &'static guns_render::guns_world::Map { &maps::PACIFIC }
        fn height(&self, _:f64, _:f64) -> f64 { 919.7 }
        fn ceiling(&self, _:f64, _:f64, _:f64) -> f64 { 920. }
    }

    #[test]
    fn coast_and_alaska_never_restore_each_others_coordinates() {
        let old = DriveSave::read(b"drive-at -34000 -6111 1.5");
        let mut truck = Wheels::free_drive(&Desert, Some(&old));
        assert_eq!(truck.snapshot().at, [51500.,-22950.]);
        truck.stand([50234.,-21456.], 1.2, &Desert);
        let text = truck.snapshot().write();
        assert!(text.starts_with("drive-pacific-at "));
        let save = DriveSave::read(text.as_bytes());
        assert_eq!(Wheels::free_drive(&Desert, Some(&save)).snapshot().at, [50234.,-21456.]);
        assert_ne!(Wheels::free_drive(&crate::Plain, Some(&save)).snapshot().at, save.at);
        assert_eq!(Wheels::free_drive(&crate::Plain, Some(&old)).snapshot().at, old.at);
    }

    #[test]
    fn passenger_and_driver_discover_separate_stops_without_alaska_events() {
        let mut truck = Wheels::free_drive(&Desert,None);
        let places = stops().collect::<Vec<_>>();
        truck.explore.tick(places[5].at, 0., 0., 0., Some(places[12].at), 0.01);
        assert_eq!(truck.explore.towns, (1<<5) | (1<<12));
        assert_eq!(truck.explore.fuel_stops, 0);
        let saved = DriveSave::read(truck.snapshot().write().as_bytes());
        assert_eq!(Wheels::free_drive(&Desert, Some(&saved)).explore.towns, (1<<5) | (1<<12));
    }

    #[test]
    fn places_use_stylised_metres_and_the_vegas_junction() {
        let places: Vec<_> = stops().collect();
        assert!(places.len() >= 14);
        let vegas = places.iter().find(|p| p.name == "Las Vegas").unwrap();
        assert_eq!(vegas.at, [VEGAS_RC_START[0], VEGAS_RC_START[1]-160.]);
        assert!(places.iter().all(|p| p.at.iter().all(|v| v.abs() <= highway::FINE_MARGIN)));
    }
}
