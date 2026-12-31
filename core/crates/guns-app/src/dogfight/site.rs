use crate::land::Land;
use guns_core::{V3, v3};
use guns_render::guns_life::Country;
use guns_render::guns_world::roads::Kind;

#[derive(Clone, Debug)]
pub struct Site {
    pub way: usize,
    pub along: f64,
    pub field: V3,
    pub right: V3,
    pub door: V3,
}

pub fn nearest(land: &dyn Land, country: Option<&dyn Country>, origin: V3) -> Option<Site> {
    let built = land.built()?;
    let roads = &built.roads;
    let mut candidates = Vec::new();
    for (way, road) in roads.ways.iter().enumerate() {
        if road.length < 210.0 || road.bridge || road.tunnel || matches!(road.kind, Kind::Rail | Kind::Taxiway) {
            continue;
        }
        let mut along = 200.0;
        while along < road.length - 10.0 {
            let ([x,z], heading) = roads.along(way, along);
            let centre = v3(x, land.height(x,z), z);
            candidates.push(((centre - origin).flat().length_sq(), way, along, centre, heading));
            along += 30.0;
        }
    }
    candidates.sort_unstable_by(|a,b| a.0.total_cmp(&b.0));
    for (_, way, along, centre, heading) in candidates {
        let forward = V3::from_heading(heading, 0.0);
        let right = V3::UP.cross(forward);
        let road = &roads.ways[way];
        let field = centre + right * (road.width * 0.5 + 32.0);
        let dry = |p: V3| {
            let h = land.height(p.x,p.z);
            h > 1.0 && (h - centre.y).abs() < 3.0 && !land.wet(p.x,p.z)
                && country.is_none_or(|c| {
                    let cover = c.cover(p.x,p.z);
                    cover.water < 0.01 && cover.forest < 0.01
                })
        };
        if !dry(field) || built.towns.near([field.x,field.z], 52.0).next().is_some() { continue; }
        if !(0..=10).all(|i| (0..=10).all(|j| {
            dry(field + forward * (i as f64 * 6.0 - 30.0) + right * (j as f64 * 6.0 - 30.0))
        })) { continue; }
        if !(0..=20).all(|i| {
            let ([x,z], _) = roads.along(way, along - i as f64 * 10.0);
            let point = v3(x,land.height(x,z),z);
            (point - centre + forward * (i as f64 * 10.0)).length() < 12.0
                && land.height(x,z) > 1.0 && !land.wet(x,z)
        }) { continue; }
        let door = centre + right * (road.right_lane() + 3.8);
        return Some(Site { way, along, field, right, door });
    }
    None
}
