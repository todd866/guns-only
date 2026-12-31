//! Gravel bars of the Knik where a small aeroplane on big tyres can land. The places are gravel in the survey, between
//! Swan Lake and Friday Creek; which part of each is fit to land on is invented. The terrain is level along them, and
//! the ground's shader takes its numbers from [`wgsl`], so that what looks soft is soft.

use guns_core::math::{cos, sin, smoothstep};
use guns_core::units::deg;

use crate::Map;

/// A stretch to land on, which can be used both ways.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bar {
    pub name: &'static str,
    /// Middle of one end, east and north, metres.
    pub from: [f64; 2],
    /// From there to the other end.
    pub heading_deg: f64,
    pub length: f64,
    pub width: f64,
    /// Share of the length after which it is soft; 1 where none of it is.
    pub soft_after: f64,
    /// How big the stones are, 0 sand .. 1 as big as a head.
    pub stones: f64,
}

pub const BARS: [Bar; 4] = [
    Bar { name: "Long bar", from: [17_310.0, 18_257.0], heading_deg: 120.0, length: 260.0, width: 15.0, soft_after: 1.0, stones: 0.25 },
    Bar { name: "Short bar", from: [15_852.0, 18_340.0], heading_deg: 120.0, length: 150.0, width: 14.0, soft_after: 1.0, stones: 0.30 },
    Bar { name: "Soft bar", from: [19_600.0, 18_640.0], heading_deg: 90.0, length: 255.0, width: 15.0, soft_after: 0.66, stones: 0.20 },
    Bar { name: "Stony bar", from: [15_370.0, 20_239.0], heading_deg: 80.0, length: 230.0, width: 13.0, soft_after: 1.0, stones: 0.60 },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Material {
    Gravel,
    /// Wet, and smooth to look at. A wheel sinks in.
    Silt,
}

/// What a wheel stands on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Footing {
    pub material: Material,
    /// 0 firm .. 1 as soft as it gets.
    pub soft: f64,
    /// 0 sand .. 1 as big as a head.
    pub stones: f64,
}

/// How far a bar reaches beyond the part that is fit to land on: at its sides and at its ends, metres.
pub const SIDE: f64 = 14.0;
pub const END: f64 = 35.0;

impl Bar {
    /// A place as metres along from [`Bar::from`] and right of the middle.
    pub fn place(&self, [east, north]: [f64; 2]) -> [f64; 2] {
        let (s, c) = (sin(deg(self.heading_deg)), cos(deg(self.heading_deg)));
        let (x, z) = (east - self.from[0], north - self.from[1]);
        [x * s + z * c, x * c - z * s]
    }

    pub fn point(&self, along: f64, right: f64) -> [f64; 2] {
        let (s, c) = (sin(deg(self.heading_deg)), cos(deg(self.heading_deg)));
        [self.from[0] + s * along + c * right, self.from[1] + c * along - s * right]
    }
}

/// Uneven, but the same for everybody: -1..1. Keep in step with [`wgsl`].
fn patchy([x, y]: [f64; 2]) -> f64 {
    sin(x * 0.21 + 2.0 * sin(y * 0.13)) * sin(y * 0.17 + 1.3)
}

/// What there is at a place on one of the bars or their edges. `None` elsewhere, where nobody has looked.
pub fn footing(map: &Map, at: [f64; 2]) -> Option<Footing> {
    if *map != crate::maps::ALASKA {
        return None;
    }
    BARS.iter().find_map(|b| {
        let [along, right] = b.place(at);
        let (over, past) = (right.abs() - b.width * 0.5, (-along).max(along - b.length));
        if over > SIDE || past > END {
            return None;
        }
        let soft = if b.soft_after < 1.0 { smoothstep(along / b.length, b.soft_after - 0.05, b.soft_after + 0.05) } else { 0.0 };
        // Nobody has rolled the big ones away at the edges.
        let rough = smoothstep(over.max(past), 0.0, 7.0);
        let stones = (b.stones + 0.14 * patchy(at) + 0.55 * rough).clamp(0.0, 1.0) * (1.0 - 0.9 * soft);
        Some(Footing { material: if soft > 0.5 { Material::Silt } else { Material::Gravel }, soft, stones })
    })
}

/// The same for the ground's shader: `bar_at(place)` gives how surely a place is on a bar, how soft it is and how big
/// its stones are, each 0..1.
pub fn wgsl() -> String {
    let rows: Vec<String> = BARS
        .iter()
        .map(|b| {
            let (s, c) = (sin(deg(b.heading_deg)), cos(deg(b.heading_deg)));
            format!("on_bar(place, Bar(vec2f({:.1}, {:.1}), vec2f({s:.8}, {c:.8}), {:.1}, {:.2}, {:.3}, {:.3}))", b.from[0], b.from[1], b.length, b.width * 0.5, b.soft_after, b.stones)
        })
        .collect();
    let edge = |f: fn(f64, f64) -> f64, k: usize, far: f64| BARS.iter().flat_map(|b| [b.from[k], b.point(b.length, 0.0)[k]]).reduce(f).unwrap_or(0.0) + far;
    format!(
        "struct Bar {{ from_: vec2f, ahead: vec2f, long: f32, half_width: f32, soft_after: f32, stones: f32 }}
fn on_bar(place: vec2f, b: Bar) -> vec3f {{
  let q = place - b.from_;
  let along = dot(q, b.ahead);
  let over = abs(q.x * b.ahead.y - q.y * b.ahead.x) - b.half_width;
  let past = max(-along, along - b.long);
  if (over > {SIDE:.1} || past > {END:.1}) {{ return vec3f(0.0); }}
  var soft_ = 0.0;
  if (b.soft_after < 1.0) {{ soft_ = smoothstep(b.soft_after - 0.05, b.soft_after + 0.05, along / b.long); }}
  let rough = smoothstep(0.0, 7.0, max(over, past));
  let uneven = sin(place.x * 0.21 + 2.0 * sin(place.y * 0.13)) * sin(place.y * 0.17 + 1.3);
  let stones = clamp(b.stones + 0.14 * uneven + 0.55 * rough, 0.0, 1.0) * (1.0 - 0.9 * soft_);
  return vec3f(smoothstep({SIDE:.1}, {:.1}, over) * smoothstep({END:.1}, {:.1}, past), soft_, stones);
}}
// Bars lie apart, so at most one of these is not nothing. A list of them would be laid out in memory for every pixel of
// ground in the world, which costs more than all the rest of this.
fn bar_at(place: vec2f) -> vec3f {{
  if (place.x < {:.1} || place.x > {:.1} || place.y < {:.1} || place.y > {:.1}) {{ return vec3f(0.0); }}
  return {};
}}
",
        SIDE - 6.0,
        END - 12.0,
        edge(f64::min, 0, -60.0),
        edge(f64::max, 0, 60.0),
        edge(f64::min, 1, -60.0),
        edge(f64::max, 1, 60.0),
        rows.join(" + "),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::maps::{ALASKA, CANYON};
    use crate::{Ground, Pack};

    /// The simulation and the picture read the same grid, so what is level in it is level under a wheel.
    #[test]
    fn they_are_level_and_long_enough() {
        let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/world/alaska.gwp")).unwrap();
        let ground = Ground::read(&Pack::open(&bytes).unwrap()).unwrap();
        for b in BARS {
            let height = |along: f64, right: f64| {
                let p = b.point(along, right);
                ground.height(p[0], p[1])
            };
            let first = height(0.0, 0.0);
            for i in 0..=(b.length / 2.5) as i32 {
                for right in [-b.width * 0.5, 0.0, b.width * 0.5] {
                    let h = height(f64::from(i) * 2.5, right);
                    assert!((h - first).abs() < 0.03, "{}: {h} against {first} at {} {right}", b.name, f64::from(i) * 2.5);
                }
            }
            // And no step on the way off it.
            for right in (0..60).map(|k| f64::from(k) * 2.0) {
                assert!((height(b.length * 0.5, right + 2.0) - height(b.length * 0.5, right)).abs() < 0.12, "{} {right}", b.name);
            }
        }
    }

    /// The ground's shader adds up what each of them gives.
    #[test]
    fn they_lie_apart() {
        for (i, a) in BARS.iter().enumerate() {
            for b in &BARS[i + 1..] {
                let [east, north] = [a.from[0] - b.from[0], a.from[1] - b.from[1]];
                let room = a.length + b.length + 2.0 * (SIDE + END);
                assert!(room * room < east * east + north * north, "{} and {}", a.name, b.name);
            }
        }
    }

    #[test]
    fn what_a_wheel_finds() {
        let [long, _, soft, stony] = BARS;
        let on = |b: &Bar, along: f64, right: f64| footing(&ALASKA, b.point(along, right));
        assert!((0..26).all(|i| on(&long, f64::from(i) * 10.0, 0.0).is_some_and(|f| f.material == Material::Gravel && f.soft == 0.0 && f.stones < 0.45)));
        assert_eq!(on(&soft, 100.0, 0.0).unwrap().material, Material::Gravel);
        assert_eq!(on(&soft, 220.0, 3.0).unwrap().material, Material::Silt);
        assert!(on(&stony, 100.0, 0.0).unwrap().stones > on(&long, 100.0, 0.0).unwrap().stones);
        assert!(on(&long, 100.0, 40.0).is_none() && footing(&CANYON, long.from).is_none());
        let [along, right] = long.place(long.point(77.0, -5.0));
        assert!((along - 77.0).abs() < 1e-6 && (right + 5.0).abs() < 1e-6);
    }
}
