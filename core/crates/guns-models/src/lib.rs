//! Aircraft and cockpit models: from a glTF file to something the graphics card can draw.
//!
//! The files use glTF axes (nose +Z, up +Y, the pilot's right -X). Reading mirrors X, so that
//! everything after this module is in body axes: X right, Y up, Z forward. The whole model becomes
//! one list of triangles whose corners each name the part they belong to. A jet with twenty moving
//! parts is then still a single draw.

pub mod whole;
pub mod affine;
pub mod cloth;
pub mod combiner;
pub mod flat;
mod glb;
mod instructor;
pub mod living;
pub mod packed;
pub mod shade;
pub mod signer;
mod tangents;
pub mod textures;

use std::collections::HashMap;
use std::ops::Range;

use crate::affine::Affine;
use glb::{Glb, Node};
use guns_core::{Quat, V3, math, units::deg, v3};

pub use glb::{ModelError, fault};

/// Surfaces the shader treats differently. Any other name is drawn from its textures alone.
/// `material_constants` hands the same numbers to the shaders.
const MATERIALS: [&str; 14] = [
    "plain", "canopy_glass", "nozzle_hot", "nozzle_metal", "visor", "screen", "light_red", "light_green", "light_white", "tyre", "seat", "hud_glass", "skin", "gear_handle",
];

const SCREEN: u8 = 5;
const HUD_GLASS: u8 = 11;
const GEAR_HANDLE: u8 = 13;

/// The cockpit displays, and where each finds its picture in the one texture they share: corner
/// and size, as shares of its width and height.
pub const SCREENS: [(&str, [f32; 4]); 6] = [
    ("screen_main", [0.0, 0.0, 0.5, 0.5]),
    ("screen_left", [0.5, 0.0, 0.5, 0.5]),
    ("screen_right", [0.0, 0.5, 0.5, 0.5]),
    ("screen_lower", [0.5, 0.5, 0.25, 0.25]),
    ("screen_upfront_l", [0.5, 0.75, 0.25, 0.1875]),
    ("screen_upfront_r", [0.75, 0.75, 0.25, 0.1875]),
];

/// The materials and screens as shader constants, so that the numbers cannot drift apart.
pub fn material_constants() -> String {
    let materials = MATERIALS.iter().enumerate().map(|(i, name)| format!("const {}: u32 = {i}u;\n", name.to_uppercase()));
    let rects = SCREENS.iter().map(|(_, [x, y, w, h])| format!("vec4f({x:?}, {y:?}, {w:?}, {h:?}), ")).collect::<String>();
    materials.chain([format!("const SCREEN_RECTS = array<vec4f, {}>({rects});\n", SCREENS.len())]).collect()
}

/// One piece that moves as a whole.
#[derive(Clone, Debug)]
pub struct Part {
    pub name: String,
    pub parent: Option<usize>,
    /// Where it sits in its parent when nothing is deflected.
    pub rest: Affine,
    pub hinge: Option<Hinge>,
    /// For a control stick, which turns sideways as well.
    pub second_hinge: Option<Hinge>,
    /// The middle of its surface, in its own axes. It tells which way the part swings.
    pub middle: V3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hinge {
    pub axis: V3,
    /// Limits of travel, radians, in the sense of the determinant cross product.
    pub min: f64,
    pub max: f64,
}

/// What a depth-only pass needs of a corner.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Place {
    pub pos: [f32; 3],
    /// Part, material, which screen, and how much of the sky is hidden from it: 0 none .. 255 all.
    pub owner: [u8; 4],
}

/// What only shading needs.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Look {
    /// xyz, and in w which side the third tangent axis is on.
    pub normal: [i16; 4],
    pub tangent: [i8; 4],
    pub uv: [u16; 2],
    /// Where outside is from here, and in w how much of it is seen.
    pub seen: [i8; 4],
    /// Light that arrives off everything around: how it leans, and in w how much on average.
    pub second: [i8; 4],
}

pub struct Model {
    pub parts: Vec<Part>,
    pub places: Vec<Place>,
    pub looks: Vec<Look>,
    pub indices: Vec<u32>,
    pub solid: Range<u32>,
    /// The part of `solid` that is the frame of the canopy.
    pub canopy: Range<u32>,
    pub glass: Range<u32>,
    pub locators: HashMap<String, V3>,
    /// The outermost points in all directions, for fitting shadows and measuring size.
    pub reach: Vec<V3>,
}

/// One corner while the model is being put together, in the axes of its part.
#[derive(Clone, Copy)]
struct Corner {
    pos: V3,
    normal: V3,
    uv: [f32; 2],
    owner: [u8; 4],
    /// Daylight, straight and second-hand: see [`shade::daylight`]. All nought where nobody has worked it out.
    seen: [i8; 4],
    second: [i8; 4],
}

/// A model that has been read and fitted out: its corners, and its triangles by when they are drawn.
struct Sorted {
    parts: Vec<Part>,
    corners: Vec<Corner>,
    solid: Vec<u32>,
    canopy: Vec<u32>,
    glass: Vec<u32>,
}

impl Sorted {
    fn read(bytes: &[u8]) -> Result<Sorted, ModelError> {
        let glb = Glb::read(bytes)?;
        let nodes = &glb.scene.nodes;
        if nodes.len() > 256 {
            return fault("more than 256 parts");
        }
        let mut parts: Vec<Part> = nodes.iter().map(read_part).collect();
        for (i, node) in nodes.iter().enumerate() {
            for &child in &node.children {
                parts.get_mut(child).ok_or(ModelError("a missing part".into()))?.parent = Some(i);
            }
        }
        let whole = parts.iter().any(|p| p.name == whole::MARK);
        let (mut corners, mut solid, mut canopy, mut glass) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for (i, node) in nodes.iter().enumerate() {
            let Some(mesh) = node.mesh.and_then(|m| glb.scene.meshes.get(m)) else { continue };
            let first = corners.len();
            let screen = SCREENS.iter().position(|(name, _)| *name == node.name);
            for primitive in &mesh.primitives {
                let (named, page) = whole::material(primitive.material.and_then(|m| glb.scene.materials.get(m)).map_or("", |m| &m.name));
                let material = match node.name.as_str() {
                    _ if whole => named,
                    _ if screen.is_some() => SCREEN,
                    // Called canopy glass in the file, but it is a different glass.
                    "hud_glass" => HUD_GLASS,
                    "undercarriage_handle" => GEAR_HANDLE,
                    _ => material_of(&glb, primitive.material),
                };
                let start = corners.len() as u32;
                read_corners(&glb, &primitive.attributes, node.extras.size.unwrap_or(1.0), [i as u8, material, if whole { page } else { screen.unwrap_or(0) as u8 }, 0], !whole, &mut corners)?;
                let list = match primitive.indices {
                    Some(accessor) => glb.indices(accessor)?,
                    None => (0..corners.len() as u32 - start).collect(),
                };
                if list.iter().any(|&k| start + k >= corners.len() as u32) {
                    return fault(format!("{} has a triangle with a missing corner", node.name));
                }
                // Mirroring turned every triangle inside out; swapping two corners turns it back.
                let into = match node.name.as_str() {
                    _ if is_glass(material) => &mut glass,
                    // The rear bow must depth-test against the instructor in the same close pass.
                    "canopy" | "instructor" | "instructor_head" | "instructor_hose" => &mut canopy,
                    _ => &mut solid,
                };
                into.extend(list.as_chunks::<3>().0.iter().flat_map(|t| [start + t[0], start + t[2], start + t[1]]));
            }
            if corners.len() > first {
                parts[i].middle = middle(&corners, i as u8);
            }
        }
        if whole {
            return Ok(Sorted { parts, corners, solid, canopy, glass });
        }
        instructor::fit(&mut parts, &mut corners, &mut canopy);
        Ok(Sorted { parts, corners, solid, canopy, glass })
    }
}

impl Model {
    pub fn read(bytes: &[u8]) -> Result<Model, ModelError> {
        let Sorted { parts, corners, solid, canopy, glass } = Sorted::read(bytes)?;
        Model::finish(parts, corners, solid, canopy, glass)
    }

    /// The part that is the same for a model from a file and one made here.
    fn finish(mut parts: Vec<Part>, mut corners: Vec<Corner>, solid: Vec<u32>, mut canopy: Vec<u32>, mut glass: Vec<u32>) -> Result<Model, ModelError> {
        part_the_head(&mut parts, &mut corners);
        hang_wheels(&mut parts);
        let frame = solid.len() as u32;
        let mut indices = solid;
        indices.append(&mut canopy);
        let split = indices.len() as u32;
        indices.append(&mut glass);
        if indices.is_empty() {
            return fault("no triangles in the file");
        }
        let looks = tangents::looks(&mut corners, &mut indices);
        let places = corners.iter().map(|c| Place { pos: c.pos.to_f32(), owner: c.owner }).collect();
        let rest = at_rest(&parts);
        let reach = reach(corners.iter().map(|c| rest[c.owner[0] as usize].point(c.pos)));
        let locators = parts.iter().zip(&rest).filter(|(p, _)| p.name.starts_with("loc_")).map(|(p, r)| (p.name.clone(), r.origin)).collect();
        let end = indices.len() as u32;
        Ok(Model { parts, places, looks, indices, solid: 0..split, canopy: frame..split, glass: split..end, locators, reach })
    }

    pub fn locator(&self, name: &str) -> Option<V3> {
        self.locators.get(name).copied()
    }
}

/// Every part in body axes with nothing deflected.
pub fn at_rest(parts: &[Part]) -> Vec<Affine> {
    compose(parts, |_| Affine::IDENTITY)
}

/// Every part in body axes, after moving part `i` by `motion(i)` in its own axes.
pub fn compose(parts: &[Part], motion: impl Fn(usize) -> Affine) -> Vec<Affine> {
    let own: Vec<Affine> = parts.iter().enumerate().map(|(i, p)| p.rest.of(&motion(i))).collect();
    (0..parts.len())
        .map(|i| {
            let (mut place, mut at) = (own[i], parts[i].parent);
            while let Some(up) = at {
                place = own[up].of(&place);
                at = parts[up].parent;
            }
            place
        })
        .collect()
}

/// The neck of a pilot who is modelled in one piece, in body axes: where the head turns, and what is above
/// it and behind its front belongs to the head.
const NECK: V3 = v3(0.0, 0.93, 6.80);
const CHIN: f64 = 7.02;

/// Give the pilot's head a part of its own, so that it can turn.
fn part_the_head(parts: &mut Vec<Part>, corners: &mut [Corner]) {
    let Some(pilot) = parts.iter().position(|p| p.name == "pilot").filter(|_| parts.len() < 256) else { return };
    let head = parts.len() as u8;
    parts.push(Part { name: "head".into(), parent: Some(pilot), rest: Affine { origin: NECK, ..Affine::IDENTITY }, hinge: None, second_hinge: None, middle: V3::ZERO });
    for c in corners.iter_mut().filter(|c| c.owner[0] as usize == pilot && c.pos.y > NECK.y && c.pos.z < CHIN) {
        c.pos -= NECK;
        c.owner[0] = head;
    }
}

/// Wheels come as parts of their own, beside the leg that carries them. Hang each on its leg, so
/// that it follows when the leg folds.
fn hang_wheels(parts: &mut [Part]) {
    for i in 0..parts.len() {
        let leg = parts[i].name.strip_prefix("wheel_").map(|which| format!("gear_{which}"));
        if let Some(leg) = leg.and_then(|name| parts.iter().position(|p| p.name == name)) {
            parts[i].rest = parts[leg].rest.undone().of(&parts[i].rest);
            parts[i].parent = Some(leg);
        }
    }
}

fn read_part(node: &Node) -> Part {
    let [x, y, z, w] = node.rotation;
    let turn = Affine::new(Quat::new(w, x, y, z).normalized(), v3(node.translation[0], node.translation[1], node.translation[2]));
    let rest = Affine { x: turn.x * node.scale[0], y: turn.y * node.scale[1], z: turn.z * node.scale[2], origin: turn.origin };
    // A mirror also reverses the sense of every rotation, which swaps the two limits.
    let hinge = |axis: Option<[f64; 3]>, min_deg: f64, max_deg: f64| {
        axis.map(|[x, y, z]| Hinge { axis: v3(-x, y, z).unit(), min: -deg(max_deg), max: -deg(min_deg) })
    };
    let e = &node.extras;
    Part {
        name: node.name.clone(),
        parent: None,
        rest: rest.mirrored(),
        hinge: hinge(e.axis, e.min_deg, e.max_deg),
        second_hinge: hinge(e.axis2, e.min2_deg, e.max2_deg),
        middle: V3::ZERO,
    }
}

fn material_of(glb: &Glb<'_>, index: Option<usize>) -> u8 {
    let name = index.and_then(|i| glb.scene.materials.get(i)).map_or("", |m| m.name.as_str());
    // Blender numbers repeated names: "visor.001" is still a visor.
    let name = match name.split('.').next().unwrap_or(name) {
        // All of these are the outside of an aircraft, under the same coat of paint.
        "skin_dark" | "radome" | "canopy_frame" => "skin",
        name => name,
    };
    MATERIALS.iter().position(|m| *m == name).unwrap_or(0) as u8
}

fn is_glass(material: u8) -> bool {
    matches!(MATERIALS[material as usize], "canopy_glass" | "hud_glass")
}

/// How far to each side of its middle a canopy is bent round into one piece, metres.
const ONE_PIECE: f64 = 0.25;

fn read_corners(glb: &Glb<'_>, from: &glb::Attributes, size: f64, owner: [u8; 4], bend: bool, into: &mut Vec<Corner>) -> Result<(), ModelError> {
    let pos = glb.directions(from.position)?;
    let normal = glb.directions(from.normal)?;
    let uv = match from.uv {
        Some(accessor) => glb.floats::<2>(accessor)?,
        None => vec![[0.0; 2]; pos.len()],
    };
    let shade = match from.shade {
        Some(accessor) => glb.bytes(accessor)?,
        None => vec![0; pos.len()],
    };
    let quads = |from: Option<usize>| from.map_or_else(|| Ok(vec![[0; 4]; pos.len()]), |accessor| glb.quads(accessor));
    let (seen, second) = (quads(from.seen)?, quads(from.second)?);
    if [normal.len(), uv.len(), shade.len(), seen.len(), second.len()].iter().any(|n| *n != pos.len()) {
        return fault("corners without a normal, texture position or shade");
    }
    let flip = |v: V3| v3(-v.x, v.y, v.z);
    // The two halves of a canopy meet along the middle of it at an angle in the files, and in one piece of glass. From inside the
    // sun would light one half of the picture and not the other.
    let canopy = bend && MATERIALS[owner[1] as usize] == "canopy_glass";
    let bent = |at: V3, n: V3| if canopy { V3 { x: n.x * math::ramp((at.x * size).abs(), 0.0, ONE_PIECE), ..n } } else { n };
    into.extend((0..pos.len()).map(|i| Corner {
        pos: flip(pos[i]) * size,
        normal: bent(pos[i], flip(normal[i])).unit_or(V3::UP),
        uv: uv[i],
        owner: [owner[0], owner[1], owner[2], shade[i]],
        seen: [-seen[i][0], seen[i][1], seen[i][2], seen[i][3]],
        second: [-second[i][0], second[i][1], second[i][2], second[i][3]],
    }));
    Ok(())
}

fn middle(corners: &[Corner], part: u8) -> V3 {
    let own = corners.iter().filter(|c| c.owner[0] == part);
    let (sum, n) = own.fold((V3::ZERO, 0.0), |(sum, n), c| (sum + c.pos, n + 1.0));
    sum * (1.0 / f64::max(n, 1.0))
}

/// The furthest point in each of a spread of directions.
fn reach(points: impl Iterator<Item = V3>) -> Vec<V3> {
    const DIRECTIONS: usize = 96;
    let golden = math::PI * (3.0 - 5f64.sqrt());
    let directions: Vec<V3> = (0..DIRECTIONS)
        .map(|i| V3::from_heading(golden * i as f64, math::asin(1.0 - 2.0 * (i as f64 + 0.5) / DIRECTIONS as f64)))
        .collect();
    let mut best = vec![(f64::MIN, V3::ZERO); DIRECTIONS];
    for p in points {
        for (d, b) in directions.iter().zip(&mut best) {
            let far = p.dot(*d);
            if far > b.0 {
                *b = (far, p);
            }
        }
    }
    best.into_iter().map(|b| b.1).collect()
}
pub mod lodge;
pub mod skibase;

#[cfg(test)]
mod cockpit_shell_tests {
    use super::*;

    fn check_closed_shell(bytes: &[u8], eye: V3, hidden: &[&str], max_tris: usize, label: &str) {
        let model = Model::read(bytes).unwrap_or_else(|e| panic!("{label}: {e}"));
        let tri_count = model.indices.len() / 3;
        assert!(tri_count <= max_tris, "{label}: {tri_count} tris > {max_tris}");
        let rest = at_rest(&model.parts);
        let hidden_ids: Vec<u8> = model.parts.iter().enumerate()
            .filter(|(_, p)| hidden.contains(&p.name.as_str()))
            .map(|(i, _)| i as u8)
            .collect();
        let mut tris = Vec::with_capacity(tri_count);
        for tri in model.indices.as_chunks::<3>().0 {
            let owner = model.places[tri[0] as usize].owner[0];
            if hidden_ids.contains(&owner) { continue; }
            let pts = tri.map(|k| {
                let p = model.places[k as usize];
                let q = v3(f64::from(p.pos[0]), f64::from(p.pos[1]), f64::from(p.pos[2]));
                rest[p.owner[0] as usize].point(q)
            });
            let e1 = pts[1] - pts[0];
            let e2 = pts[2] - pts[0];
            let gn = e1.cross(e2);
            if gn.length_sq() > 1e-16 {
                tris.push((pts[0], e1, e2, gn));
            }
        }
        const RAYS: usize = 2000;
        let golden = math::PI * (3.0 - 5f64.sqrt());
        let (mut misses, mut backfaces) = (0usize, 0usize);
        for i in 0..RAYS {
            let d = V3::from_heading(golden * i as f64, math::asin(1.0 - 2.0 * (i as f64 + 0.5) / RAYS as f64));
            let mut best_t = f64::INFINITY;
            let mut best_face = 0.0;
            for &(v0, e1, e2, gn) in &tris {
                let h = d.cross(e2);
                let a = e1.dot(h);
                if a.abs() <= 1e-11 { continue; }
                let f = 1.0 / a;
                let s = eye - v0;
                let u = f * s.dot(h);
                if !(-1e-6..=1.0 + 1e-6).contains(&u) { continue; }
                let q = s.cross(e1);
                let v = f * d.dot(q);
                if v < -1e-6 || u + v > 1.0 + 1e-6 { continue; }
                let t = f * e2.dot(q);
                if t > 0.02 && t < best_t {
                    best_t = t;
                    best_face = d.dot(gn);
                }
            }
            if !best_t.is_finite() {
                misses += 1;
            } else if best_face > 0.0 {
                backfaces += 1;
            }
        }
        assert_eq!(misses, 0, "{label}: {misses}/{RAYS} rays missed the cockpit shell");
        assert_eq!(backfaces, 0, "{label}: {backfaces}/{RAYS} rays hit backfaces");
    }

    #[test]
    fn gunship_cockpit_is_closed_and_front_facing_from_both_seats() {
        let bytes = include_bytes!("../../../assets/models/gunship_cockpit.glb");
        check_closed_shell(bytes, V3::ZERO, &["rear_head"], 30_000, "gunship rear");
        check_closed_shell(bytes, v3(0.0, -0.42, 1.51), &["helmet"], 30_000, "gunship front");
    }

    /// A jet from its seat: nothing missing and nothing inside out. Its glass is part of the outside, in `outside`, of which the
    /// parts that `seen` names are drawn.
    fn check_jet(inside: &[u8], outside: &[u8], seen: impl Fn(&str, bool) -> bool, open_sides: bool, label: &str) {
        let (cockpit, exterior) = (Model::read(inside).unwrap(), Model::read(outside).unwrap());
        let eye = exterior.locator("loc_eye").unwrap();
        let mut tris: Vec<([V3; 3], bool, &'static str)> = Vec::new();
        for (model, from, tag) in [(&cockpit, V3::ZERO, "inside"), (&exterior, eye, "outside")] {
            let rest = at_rest(&model.parts);
            for (range, is_glass) in [(model.solid.clone(), false), (model.glass.clone(), true)] {
                for t in model.indices[range.start as usize..range.end as usize].as_chunks::<3>().0 {
                    let part = &model.parts[model.places[t[0] as usize].owner[0] as usize].name;
                    if tag == "outside" && !seen(part, is_glass) { continue; }
                    let pts = t.map(|i| {
                        let p = model.places[i as usize];
                        rest[p.owner[0] as usize].point(v3(f64::from(p.pos[0]), f64::from(p.pos[1]), f64::from(p.pos[2]))) - from
                    });
                    tris.push((pts, is_glass, tag));
                }
            }
        }
        let golden = math::PI * (3.0 - 5.0_f64.sqrt());
        let (mut misses, mut backfaces) = (0usize, 0usize);
        let mut bf_detail = String::new();
        for i in 0..2000usize {
            let y = 1.0 - 2.0 * (i as f64 + 0.5) / 2000.0;
            let r = (1.0 - y * y).max(0.0).sqrt();
            let (s, c) = math::sin_cos(golden * i as f64);
            let d = v3(r * c, y, r * s);
            let mut best: Option<(f64, bool, bool, &'static str)> = None;
            for &(pts, is_glass, tag) in &tris {
                let e1 = pts[1] - pts[0];
                let e2 = pts[2] - pts[0];
                let h = d.cross(e2);
                let a = e1.dot(h);
                if a.abs() < 1e-10 { continue; }
                let f = 1.0 / a;
                let sv = -pts[0];
                let u = f * sv.dot(h);
                if !(-1e-6..=1.0 + 1e-6).contains(&u) { continue; }
                let q = sv.cross(e1);
                let v = f * d.dot(q);
                if v < -1e-6 || u + v > 1.0 + 1e-6 { continue; }
                let dist = f * e2.dot(q);
                if dist <= 0.02 { continue; }
                if best.is_none_or(|b| dist < b.0) {
                    let front = d.dot(e1.cross(e2)) < 0.0;
                    best = Some((dist, is_glass, front, tag));
                }
            }
            match best {
                // Our rail stands a little lower than the edge of the glass, and the sides stay open there: nobody sees where glass begins.
                None => misses += usize::from(!(open_sides && d.x.abs() > 0.55 && (-0.6..-0.35).contains(&d.y))),
                Some((dist, false, false, tag)) => {
                    backfaces += 1;
                    let p = d * dist;
                    bf_detail.push_str(&format!("[{tag} at ({:.3},{:.3},{:.3})] ", p.x, p.y, p.z));
                }
                _ => {}
            }
        }
        assert_eq!((misses, backfaces), (0, 0), "{label}: {bf_detail}");
    }

    #[test]
    fn the_fighter_has_no_holes_from_the_seat() {
        check_jet(include_bytes!("../../../assets/models/cockpit.glb"), include_bytes!("../../../assets/models/f15_lod0.glb"), |_, glass| glass, true, "the fighter");
    }

    #[test]
    fn the_trainer_has_no_holes_from_the_seat() {
        let seen = |part: &str, _| !matches!(part, "cockpit_tub" | "seat" | "pilot");
        check_jet(include_bytes!("../../../assets/models/swift_cockpit.glb"), include_bytes!("../../../assets/models/swift_lod0.glb"), seen, false, "the trainer");
    }
}
