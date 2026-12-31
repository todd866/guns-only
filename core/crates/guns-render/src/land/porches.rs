//! Reusable, single-instance entrances. Local +Z faces out into the yard.
//! The wall is one metre behind the origin, the door sill 52 cm above it.
use super::company::{Color, Making, METAL, WOOL, GLASS};
use super::kit::Kit;

const PLANK:Color=[0.32,0.18,0.084];
const END:Color=[0.145,0.074,0.038];
const TRIM:Color=[0.64,0.61,0.51];
const IRON:Color=[0.038,0.042,0.046];
pub(super) const NAMES:[&str;2]=["porch_spruce","porch_oxide"];

pub(super) const STACKS:[&str;2]=["ridge_brick","ridge_stove"];

/// Origin on the ridge. Bury the bottom course on both slopes, including
/// the rounding of the house position to the building grid.
fn stacks(kit:&mut Kit) {
    for (i,name) in STACKS.into_iter().enumerate() {
        let first=kit.indices.len() as u32;
        let mut m=Making {kit};
        let simple;
        if i==0 {
            let brick=[0.245,0.077,0.039];
            m.slab([-0.36,-0.61,-0.255],[0.36,0.95,0.255],brick,WOOL);
            simple=m.kit.indices.len() as u32-first;
            m.slab([-0.428,0.94,-0.32],[0.428,1.04,0.32],[0.27,0.255,0.22],WOOL);
            m.slab([-0.23,1.03,-0.14],[0.23,1.23,0.14],IRON,METAL);
            m.slab([-0.39,0.805,-0.28],[0.39,0.91,0.28],[0.19,0.055,0.03],WOOL);
            m.slab([-0.29,1.22,-0.2],[0.29,1.255,0.2],[0.12,0.12,0.11],METAL);
            // Stagger the vertical mortar joints between courses.
            let mortar=[0.31,0.23,0.177];
            for row in 0..8 {
                let y=row as f32*0.1;
                m.slab([-0.363,y,-0.258],[0.363,y+0.011,0.258],mortar,WOOL);
                for j in 0..3 {
                    let x=-0.30+0.24*j as f32+(row%2) as f32*0.12;
                    m.slab([x,y,-0.258],[x+0.011,y+0.1,0.258],mortar,WOOL);
                }
            }
        } else {
            let steel=[0.30,0.32,0.325];
            m.stick([0.,-0.56,0.],[0.,1.39,0.],[0.146;2],steel,METAL);
            simple=m.kit.indices.len() as u32-first;
            m.frustum([-0.245;2],[0.245;2],1.38,[-0.11;2],[0.11;2],1.49,IRON,METAL);
            m.stick([0.,-0.46,0.],[0.,0.19,0.],[0.355,0.164],IRON,METAL);
            for y in [0.22,0.91,1.23] {
                m.stick([0.,y,0.],[0.,y+0.045,0.],[0.162;2],IRON,METAL);
            }
            m.stick([0.,1.28,0.],[0.,1.38,0.],[0.152;2],[0.018;3],METAL);
        }
        let span=(first,m.kit.indices.len() as u32-first);
        kit.file(name,span);
        kit.items.last_mut().unwrap().set([span,(first,simple),(first,simple)]);
    }
}

pub(super) fn add(kit:&mut Kit) {
    stacks(kit);
    for (i,name) in NAMES.into_iter().enumerate() {
        let first=kit.indices.len() as u32;
        let mut m=Making {kit};
        let roof=if i==0 {[0.038,0.10,0.077]} else {[0.23,0.059,0.032]};
        // Reuse the first part of the index range at street distance.
        m.slab([-1.03,-0.60,-1.11],[1.03,0.47,0.26],END,WOOL);
        for x in [-0.91,0.91] {
            m.slab([x-0.064,0.46,0.058],[x+0.064,2.83,0.186],TRIM,WOOL);
        }
        m.slab([-1.15,2.77,-1.12],[1.15,2.91,0.46],roof,METAL);
        let simple=m.kit.indices.len() as u32-first;
        for (z,y) in [(0.26,0.33),(0.56,0.165)] {
            m.slab([-0.77,-0.59,z-0.01],[0.77,y,z+0.30],END,WOOL);
            m.slab([-0.80,y,z-0.015],[0.80,y+0.033,z+0.33],PLANK,WOOL);
        }
        for j in 0..8 {
            let z=j as f32*0.16-1.;
            let board=PLANK.map(|v|v*(0.91+0.05*((j*3)%5) as f32));
            m.slab([-1.055,0.469,z],[1.055,0.507,z+0.154],board,WOOL);
        }
        m.slab([-1.15,2.71,-1.12],[1.15,2.78,0.46],TRIM,WOOL);
        m.sheet([[-1.15,2.71,-1.12],[1.15,2.71,-1.12],[1.15,2.71,0.46],[-1.15,2.71,0.46]],END,WOOL);
        for x in [-0.91,0.91] {
            m.slab([x-0.095,0.50,0.03],[x+0.095,0.72,0.214],IRON,METAL);
            m.slab([x-0.075,1.31,-1.10],[x+0.075,1.38,0.16],PLANK,WOOL);
            m.stick([x,2.28,0.12],[x,2.73,-0.34],[0.05,0.05],PLANK,WOOL);
            for z in [-0.78,-0.51,-0.24] {
                m.slab([x-0.024,0.50,z],[x+0.024,1.32,z+0.048],IRON,METAL);
            }
        }
        // Lantern, coir mat and one small sign of the people living here.
        m.slab([0.61,1.93,-1.12],[0.79,2.22,-0.83],IRON,METAL);
        m.slab([0.625,1.97,-0.85],[0.775,2.17,-0.81],[0.94,0.71,0.38],GLASS);
        m.slab([-0.43,0.508,-0.87],[0.43,0.525,-0.35],[0.12,0.071,0.034],WOOL);
        if i==0 {
            // Pair of red rubber boots with dark cuffs and soles.
            for x in [-0.74,-0.57] {
                m.slab([x-0.064,0.507,-0.62],[x+0.064,0.54,-0.33],IRON,WOOL);
                m.slab([x-0.061,0.54,-0.62],[x+0.061,0.63,-0.34],[0.48,0.031,0.016],WOOL);
                m.slab([x-0.06,0.62,-0.62],[x+0.06,0.84,-0.47],[0.48,0.031,0.016],WOOL);
                m.slab([x-0.065,0.83,-0.625],[x+0.065,0.86,-0.465],IRON,WOOL);
            }
        } else {
            m.slab([-0.81,0.507,-0.77],[-0.45,0.78,-0.37],[0.46,0.28,0.13],WOOL);
            m.slab([-0.66,0.54,-0.771],[-0.60,0.783,-0.369],[0.30,0.16,0.07],WOOL);
            m.slab([-0.58,0.78,-0.65],[-0.47,0.785,-0.47],TRIM,WOOL);
        }
        let span=(first,m.kit.indices.len() as u32-first);
        kit.file(name,span);
        kit.items.last_mut().unwrap().set([span,(first,simple),(first,simple)]);
    }
}

/// From the bottom tread to the edge of a local street. Never aim across
/// the house at a closer road on the opposite side of the property.
pub(super) fn walk(
    built: &super::clear::Built,
    ground: &guns_world::Ground,
    from: [f64; 2],
    facing: [f64; 2],
) -> Option<[f64; 2]> {
    use guns_world::roads::Kind;
    let roads = &built.roads;
    let mut best = 34.;
    let mut end = None;
    let nearby=roads.near(from,38.);
    for &w in &nearby {
        let way = &roads.ways[w];
        if way.tunnel || way.bridge || !matches!(way.kind, Kind::Street | Kind::Service | Kind::Tertiary) {
            continue;
        }
        for pair in roads.line(w).windows(2) {
            let [a,b] = [pair[0],pair[1]].map(|p|p.map(f64::from));
            let [dx,dz] = [b[0]-a[0],b[1]-a[1]];
            let dot = (from[0]-a[0])*dx+(from[1]-a[1])*dz;
            let t = (dot/(dx*dx+dz*dz).max(1e-9)).clamp(0.,1.);
            let [x,z] = [a[0]+t*dx-from[0],a[1]+t*dz-from[1]];
            let dist = (x*x+z*z).sqrt();
            let length = dist-way.width*0.5;
            if length < 1. || length >= best { continue; }
            let forward = (x*facing[0]+z*facing[1])/dist;
            let score = length + 5.*(1.-forward);
            if forward < 0.40 || score >= best { continue; }
            let point = |f:f64| [from[0]+x*f*length/dist,from[1]+z*f*length/dist];
            let mut last = ground.height(from[0],from[1]);
            let steps = (length/0.8).ceil() as usize;
            let clear = (1..=steps).all(|k| {
                let p = point(k as f64/steps as f64);
                let h = ground.height(p[0],p[1]);
                let rise = (h-last).abs();
                last = h;
                h>0. && rise <= 0.27*length/steps as f64 && built.towns.over(p,0.85).next().is_none()
            });
            // At a hairpin the closest segment of this same road may
            // come between the porch and the proposed end of the walk.
            if clear && (roads.away(w,point(1.))-way.width*0.5).abs()<0.02
                && nearby.iter().all(|&other| {
                    let crossing=&roads.ways[other];
                    other==w || crossing.bridge || crossing.tunnel ||
                        roads.away(other,from)>length+crossing.width*0.5
                }) {
                best = score;
                end = Some(point(1.));
            }
        }
    }
    end
}
