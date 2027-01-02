//! Invented runs on the Alaska terrain. The first run carries the lift.
use super::{Ground, Kit, LandError, Places, company::{Making, METAL}};
use guns_core::{V3, v3};
use std::fmt::Write;

type Point = [f64; 2];
struct Hill {
    name: &'static str,
    bottom: Point,
    tops: [Point; 2],
    half: f64,
    spans: usize,
}

const HILLS: [Hill; 2] = [
    Hill { name: "Hilltop lift", bottom: [-31905., -18535.], tops: [[-31305., -18415.], [-31285., -18535.]], half: 26., spans: 12 },
    Hill { name: "Alyeska lift", bottom: [2142., -39440.], tops: [[1982., -40140.], [2127., -40140.]], half: 32., spans: 14 },
];

pub(super) fn cuts() -> impl Iterator<Item = (Point, Point, f64)> {
    HILLS.into_iter().flat_map(|h| h.tops.map(|top| (h.bottom, top, h.half)))
}

// Keep the projection in metres and full precision even on the half-float path.
pub(super) fn wgsl() -> String {
    let mut source = String::from("fn ski_cut(place: vec2f, ragged: f32) -> f32 {\n  var mask = 0.0;\n");
    for (a, b, half) in cuts() {
        let [x, z] = a;
        let [dx, dz] = [b[0] - x, b[1] - z];
        writeln!(source, "  {{
    let p = place - vec2f({x:.1}, {z:.1});
    let line = vec2f({dx:.1}, {dz:.1});
    if (all(abs(p - line * 0.5) < abs(line) * 0.5 + vec2f({half:.1}))) {{
      let t = clamp(dot(p, line) / dot(line, line), 0.0, 1.0);
      let d = length(p - line * t) + ragged;
      mask = max(mask, 1.0 - smoothstep({:.1}, {half:.1}, d));
    }}
  }}", half - 3.0).unwrap();
    }
    source.push_str("  return mask;\n}\n");
    source
}

fn along(a: Point, b: Point, t: f64) -> Point {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

impl Hill {
    fn tower(&self, i: usize) -> Point {
        along(self.bottom, self.tops[0], i as f64 / self.spans as f64)
    }
}

const STEEL: [f32; 3] = [0.09, 0.12, 0.15];
const RED: [f32; 3] = [0.82, 0.045, 0.012];

pub(super) fn lifts(kit: &mut Kit, places: &mut Places, ground: &Ground) -> Result<(), LandError> {
    for (hill,base) in HILLS.into_iter().zip(guns_models::skibase::BASES) {
        let [x, z] = hill.bottom;
        debug_assert_eq!(hill.bottom,base.tower);
        // Turn the common crossarm to meet the loading line. Keep each strand on
        // its own side as the next span turns onto the upper run.
        let approach = base.axis().cross(V3::UP);
        let origin = v3(x, ground.height(x, z), z);
        let first = kit.indices.len() as u32;
        let mut m = Making { kit };
        let axis = v3(hill.tops[0][0] - x, 0., hill.tops[0][1] - z).unit();
        let side = v3(-axis.z, 0., axis.x);
        let mut previous = V3::ZERO;
        for i in 0..=hill.spans {
            let [e, n] = hill.tower(i);
            let foot = v3(e, ground.height(e, n), n) - origin;
            let head = foot + V3::UP * 12.;
            for across in [side, axis] {
                let w = across * 0.55;
                let base = foot - V3::UP * 2.;
                m.sheet([base - w, base + w, head + w, head - w].map(V3::to_f32), STEEL, METAL);
            }
            let arm = if i==0 { approach } else { side } * 4.;
            let low = head - V3::UP * 0.8;
            m.sheet([low - arm, low + arm, head + arm, head - arm].map(V3::to_f32), RED, METAL);
            if i > 0 {
                for sign in [-1., 1.] {
                    let offset = side * (sign * 3.5);
                    let start = if i==1 { approach * (sign * 3.5) } else { offset };
                    let (a, b) = (previous + start, head + offset);
                    let edge = V3::UP * 0.16;
                    m.sheet([a - edge, b - edge, b + edge, a + edge].map(V3::to_f32), STEEL, METAL);
                    let grip = a + (b - a) * if sign < 0. { 0.35 } else { 0.65 };
                    let seat = grip - V3::UP * 3.2;
                    let bar = side * 0.14;
                    m.sheet([grip - bar, grip + bar, seat + bar, seat - bar].map(V3::to_f32), STEEL, METAL);
                    let w = side * 1.6;
                    let back = seat + V3::UP * 1.3;
                    m.sheet([seat - w, seat + w, back + w, back - w].map(V3::to_f32), RED, METAL);
                    let front = seat + axis * sign;
                    m.sheet([seat - w, seat + w, front + w, front - w].map(V3::to_f32), STEEL, METAL);
                }
            }
            previous = head;
        }
        let count = kit.indices.len() as u32 - first;
        kit.file(hill.name, (first, count));
        places.stand_at(kit, hill.name, origin, 0.)?;
    }
    super::skibase::lay(kit,places,ground)?;
    places.settle();
    Ok(())
}

#[test]
fn ski_runs_and_lifts() {
    use guns_world::{Pack, roads::Roads, towns::Towns};
    let read = |ext: &str| std::fs::read(format!("{}/../../assets/world/alaska.gw{ext}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let world = read("p");
    let ground = Ground::read(&Pack::open(&world).unwrap()).unwrap();
    let roads = Roads::read(&read("r")).unwrap();
    let towns = Towns::read(&read("t")).unwrap();
    for (hill, door) in HILLS.into_iter().zip([[-32025., -18635.], [2062., -39140.]]) {
        let [x, z] = hill.bottom;
        assert!((x - door[0]).hypot(z - door[1]) < 400.);
        for top in hill.tops {
            let mut last = ground.height(x, z);
            for i in 1..=1000 {
                let [e, n] = along(hill.bottom, top, i as f64 / 1000.);
                let height = ground.height(e, n);
                assert!(height > last, "{} at {e}, {n}", hill.name);
                last = height;
            }
        }
        // Sample each span at less than a metre, allowing for the crossarm and chairs.
        for i in 0..hill.spans {
            for j in 0..=64 {
                let p = along(hill.tower(i), hill.tower(i + 1), j as f64 / 64.);
                let margin = if j == 0 || j == 64 { 12. } else { 6. };
                assert!(roads.near(p, 64.).iter().all(|&w| roads.away(w, p) - roads.ways[w].width * 0.5 >= margin));
                assert!(towns.over(p, 6.).next().is_none());
            }
        }
    }
}

#[test]
fn the_lifts_stay_when_visitors_come_and_go() {
    use guns_world::Pack;
    let read = |path: &str| std::fs::read(format!("{}/../../assets/{path}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let world = read("world/alaska.gwp");
    let ground = Ground::read(&Pack::open(&world).unwrap()).unwrap();
    let mut kit = Kit::read(&read("scenery/scenery.gws"), false).unwrap();
    let mut places = Places::new(&kit, &ground, None, None).unwrap();
    lifts(&mut kit, &mut places, &ground).unwrap();
    places.receive(&kit, &ground, &[]).unwrap();
    for hill in HILLS {
        assert_eq!(places.standing.iter().filter(|s| kit.items[s.item].name == hill.name).count(), 1, "{}", hill.name);
    }
}
