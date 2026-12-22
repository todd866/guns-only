//! Aircraft and cockpit models: from a glTF file to something the graphics card can draw.
//!
//! The files use glTF axes (nose +Z, up +Y, the pilot's right -X). Reading mirrors X, so that
//! everything after this module is in body axes: X right, Y up, Z forward. The whole model becomes
//! one list of triangles whose corners each name the part they belong to. A jet with twenty moving
//! parts is then still a single draw.

mod glb;
mod tangents;
pub mod textures;

use std::collections::HashMap;
use std::ops::Range;

use crate::affine::Affine;
use glb::{Glb, Node, fault};
use guns_core::{Quat, V3, math, v3};

pub use glb::ModelError;

/// Surfaces the shader treats differently. Any other name is drawn from its textures alone.
/// `material_constants` hands the same numbers to the shaders.
const MATERIALS: [&str; 12] = [
    "plain", "canopy_glass", "nozzle_hot", "nozzle_metal", "visor", "screen", "light_red", "light_green", "light_white", "tyre", "seat", "hud_glass",
];

/// The materials as shader constants, so that the numbers cannot drift apart.
pub fn material_constants() -> String {
    MATERIALS.iter().enumerate().map(|(i, name)| format!("const {}: u32 = {i}u;\n", name.to_uppercase())).collect()
}

/// One piece that moves as a whole.
#[derive(Clone, Debug)]
pub struct Part {
    pub name: String,
    pub parent: Option<usize>,
    /// Where it sits in its parent when nothing is deflected.
    pub rest: Affine,
    pub hinge: Option<Hinge>,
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
    /// Part, material, and two spare.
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
}

pub struct Model {
    pub parts: Vec<Part>,
    pub places: Vec<Place>,
    pub looks: Vec<Look>,
    pub indices: Vec<u32>,
    pub solid: Range<u32>,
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
}

impl Model {
    pub fn read(bytes: &[u8]) -> Result<Model, ModelError> {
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
        let (mut corners, mut solid, mut glass) = (Vec::new(), Vec::new(), Vec::new());
        for (i, node) in nodes.iter().enumerate() {
            let Some(mesh) = node.mesh.and_then(|m| glb.scene.meshes.get(m)) else { continue };
            let first = solid.len() + glass.len();
            for primitive in &mesh.primitives {
                let material = material_of(&glb, primitive.material);
                let start = corners.len() as u32;
                read_corners(&glb, &primitive.attributes, [i as u8, material, 0, 0], &mut corners)?;
                let list = match primitive.indices {
                    Some(accessor) => glb.indices(accessor)?,
                    None => (0..corners.len() as u32 - start).collect(),
                };
                if list.iter().any(|&k| start + k >= corners.len() as u32) {
                    return fault(format!("{} has a triangle with a missing corner", node.name));
                }
                // Mirroring turned every triangle inside out; swapping two corners turns it back.
                let into = if is_glass(material) { &mut glass } else { &mut solid };
                into.extend(list.chunks_exact(3).flat_map(|t| [start + t[0], start + t[2], start + t[1]]));
            }
            if solid.len() + glass.len() > first {
                parts[i].middle = middle(&corners, i as u8);
            }
        }
        let split = solid.len() as u32;
        let mut indices = solid;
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
        Ok(Model { parts, places, looks, indices, solid: 0..split, glass: split..end, locators, reach })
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

fn read_part(node: &Node) -> Part {
    let [x, y, z, w] = node.rotation;
    let turn = Affine::new(Quat::new(w, x, y, z).normalized(), v3(node.translation[0], node.translation[1], node.translation[2]));
    let rest = Affine { x: turn.x * node.scale[0], y: turn.y * node.scale[1], z: turn.z * node.scale[2], origin: turn.origin };
    // A mirror also reverses the sense of every rotation, which swaps the two limits.
    let hinge = node.extras.axis.map(|[x, y, z]| Hinge {
        axis: v3(-x, y, z).unit(),
        min: -node.extras.max_deg * (math::PI / 180.0),
        max: -node.extras.min_deg * (math::PI / 180.0),
    });
    Part { name: node.name.clone(), parent: None, rest: rest.mirrored(), hinge, middle: V3::ZERO }
}

fn material_of(glb: &Glb<'_>, index: Option<usize>) -> u8 {
    let name = index.and_then(|i| glb.scene.materials.get(i)).map_or("", |m| m.name.as_str());
    // Blender numbers repeated names: "visor.001" is still a visor.
    let name = name.split('.').next().unwrap_or(name);
    MATERIALS.iter().position(|m| *m == name).unwrap_or(0) as u8
}

fn is_glass(material: u8) -> bool {
    matches!(MATERIALS[material as usize], "canopy_glass" | "hud_glass")
}

fn read_corners(glb: &Glb<'_>, from: &glb::Attributes, owner: [u8; 4], into: &mut Vec<Corner>) -> Result<(), ModelError> {
    let pos = glb.directions(from.position)?;
    let normal = glb.directions(from.normal)?;
    let uv = match from.uv {
        Some(accessor) => glb.floats::<2>(accessor)?,
        None => vec![[0.0; 2]; pos.len()],
    };
    if normal.len() != pos.len() || uv.len() != pos.len() {
        return fault("corners without a normal or a texture position");
    }
    let flip = |v: V3| v3(-v.x, v.y, v.z);
    into.extend((0..pos.len()).map(|i| Corner { pos: flip(pos[i]), normal: flip(normal[i]).unit_or(V3::UP), uv: uv[i], owner }));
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
