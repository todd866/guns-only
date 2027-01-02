//! A cockpit as the game shows it, in one file.
//!
//! Some insides are put together when they are read: a file, and parts that are made here and take their colour from a patch of
//! a few dots. A workshop that gives things grain, wear and lettering needs all of it at once, each face with room of its own in
//! the picture. This writes that out. What comes back is marked with an empty part named `whole`, and nothing is added to it.

use crate::glb::{Glb, ModelError, fault};
use crate::{Affine, Corner, MATERIALS, Part, SCREEN, Sorted, V3};
use guns_core::Quat;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// The name of the part that says so.
pub const MARK: &str = "whole";

/// What a face is made of, from the name its material has in such a file: the material, and which screen it is.
pub(crate) fn material(name: &str) -> (u8, u8) {
    let name = name.split('.').next().unwrap_or(name);
    if let Some(k) = name.strip_prefix("screen_").and_then(|k| k.parse().ok()) {
        return (SCREEN, k);
    }
    (MATERIALS.iter().position(|m| *m == name).unwrap_or(0) as u8, 0)
}

fn name_of(material: u8, screen: u8) -> String {
    if material == SCREEN { format!("screen_{screen}") } else { MATERIALS[material as usize].into() }
}

/// Everything in `bytes` and everything that is added to it when it is read, but for the parts named in `without`.
pub fn write(bytes: &[u8], without: &[String]) -> Result<Vec<u8>, ModelError> {
    let glb = Glb::read(bytes)?;
    if glb.scene.nodes.iter().any(|n| n.name == MARK) {
        return fault("this file is whole already");
    }
    let Sorted { parts, corners, solid, canopy, glass } = Sorted::read(bytes)?;
    // Faces that belong together: by part, and by what they are made of.
    let mut groups: BTreeMap<(u8, u8, u8), Vec<[u32; 3]>> = BTreeMap::new();
    for t in [&solid, &canopy, &glass].into_iter().flat_map(|list| list.as_chunks::<3>().0) {
        let [part, material, screen, _] = corners[t[0] as usize].owner;
        if without.contains(&parts[part as usize].name) {
            continue;
        }
        groups.entry((part, material, if material == SCREEN { screen } else { 0 })).or_default().push(*t);
    }
    let mut file = File::default();
    let mut nodes: Vec<Value> = parts.iter().map(node).collect();
    for (i, part) in parts.iter().enumerate() {
        if let Some(up) = part.parent {
            let children = nodes[up].as_object_mut().expect("a node").entry("children").or_insert_with(|| json!([]));
            children.as_array_mut().expect("a list").push(json!(i));
        }
        let own: Vec<_> = groups.range((i as u8, 0, 0)..=(i as u8, u8::MAX, u8::MAX)).collect();
        if own.is_empty() {
            continue;
        }
        let far = own.iter().flat_map(|(_, tris)| tris.iter().flatten()).map(|&k| corners[k as usize].pos);
        let size = far.fold(1e-3_f64, |m, p| m.max(p.x.abs()).max(p.y.abs()).max(p.z.abs()));
        let faces: Vec<Value> = own.iter().map(|((_, material, screen), tris)| file.faces(&corners, tris, size, name_of(*material, *screen))).collect();
        nodes[i]["mesh"] = json!(file.meshes.len());
        nodes[i]["extras"]["size"] = json!(size);
        file.meshes.push(json!({ "name": part.name, "primitives": faces }));
    }
    let mut roots: Vec<usize> = (0..parts.len()).filter(|&i| parts[i].parent.is_none()).collect();
    roots.push(nodes.len());
    nodes.push(json!({ "name": MARK }));
    Ok(file.finish(&nodes, &roots))
}

/// A part as a node, in the axes of the file.
fn node(part: &Part) -> Value {
    let Affine { x, y, z, origin } = part.rest.mirrored();
    let size = [x.length(), y.length(), z.length()];
    let turn = Quat::from_axes(x * (1.0 / size[0]), y * (1.0 / size[1]), z * (1.0 / size[2]));
    let mut extras = Map::new();
    for (hinge, [axis, min, max]) in [(part.hinge, ["axis", "min_deg", "max_deg"]), (part.second_hinge, ["axis2", "min2_deg", "max2_deg"])] {
        if let Some(h) = hinge {
            extras.insert(axis.into(), json!([-h.axis.x, h.axis.y, h.axis.z]));
            extras.insert(min.into(), json!(-h.max.to_degrees()));
            extras.insert(max.into(), json!(-h.min.to_degrees()));
        }
    }
    json!({
        "name": part.name, "extras": extras, "scale": size,
        "translation": [origin.x, origin.y, origin.z], "rotation": [turn.x, turn.y, turn.z, turn.w],
    })
}

#[derive(Default)]
struct File {
    data: Vec<u8>,
    views: Vec<Value>,
    tables: Vec<Value>,
    materials: Vec<String>,
    meshes: Vec<Value>,
}

impl File {
    fn table(&mut self, bytes: &[u8], kind: u32, shape: &str, count: usize) -> usize {
        self.data.resize(self.data.len().next_multiple_of(4), 0);
        self.tables.push(json!({ "bufferView": self.views.len(), "componentType": kind, "count": count, "type": shape }));
        self.views.push(json!({ "buffer": 0, "byteOffset": self.data.len(), "byteLength": bytes.len() }));
        self.data.extend_from_slice(bytes);
        self.tables.len() - 1
    }

    fn faces(&mut self, corners: &[Corner], tris: &[[u32; 3]], size: f64, material: String) -> Value {
        let mut new: BTreeMap<u32, u32> = BTreeMap::new();
        for &k in tris.iter().flatten() {
            new.insert(k, 0);
        }
        for (i, v) in new.values_mut().enumerate() {
            *v = i as u32;
        }
        let whole = |v: f64| ((v * 32_767.0).round() as i16).to_le_bytes();
        let three = |v: V3| [whole(-v.x), whole(v.y), whole(v.z)].concat();
        let used = || new.keys().map(|&k| &corners[k as usize]);
        let places: Vec<u8> = used().flat_map(|c| three(c.pos * (1.0 / size))).collect();
        let normals: Vec<u8> = used().flat_map(|c| three(c.normal)).collect();
        let uvs: Vec<u8> = used().flat_map(|c| c.uv).flat_map(|t| ((t.clamp(0.0, 1.0) * 65_535.0).round() as u16).to_le_bytes()).collect();
        // Left and right change places, so each triangle is turned over to face the same way.
        let list: Vec<u8> = tris.iter().flat_map(|t| [t[0], t[2], t[1]]).flat_map(|k| new[&k].to_le_bytes()).collect();
        let n = new.len();
        let place = self.table(&places, 5122, "VEC3", n);
        let ends = |end: fn(f64, f64) -> f64, from: f64| used().fold([from; 3], |m, c| [end(m[0], -c.pos.x), end(m[1], c.pos.y), end(m[2], c.pos.z)]).map(|v| (v / size * 32_767.0).round());
        self.tables[place]["min"] = json!(ends(f64::min, f64::MAX));
        self.tables[place]["max"] = json!(ends(f64::max, f64::MIN));
        let (normal, uv) = (self.table(&normals, 5122, "VEC3", n), self.table(&uvs, 5123, "VEC2", n));
        self.tables[normal]["normalized"] = json!(true);
        self.tables[uv]["normalized"] = json!(true);
        let indices = self.table(&list, 5125, "SCALAR", tris.len() * 3);
        let material = self.materials.iter().position(|m| *m == material).unwrap_or_else(|| {
            self.materials.push(material);
            self.materials.len() - 1
        });
        json!({ "attributes": { "POSITION": place, "NORMAL": normal, "TEXCOORD_0": uv }, "indices": indices, "material": material })
    }

    fn finish(mut self, nodes: &[Value], roots: &[usize]) -> Vec<u8> {
        self.data.resize(self.data.len().next_multiple_of(4), 0);
        let materials: Vec<Value> = self.materials.iter().map(|name| json!({ "name": name })).collect();
        let mut head = json!({
            "asset": { "version": "2.0" }, "scene": 0, "scenes": [{ "nodes": roots }], "nodes": nodes, "meshes": self.meshes, "materials": materials,
            "accessors": self.tables, "bufferViews": self.views, "buffers": [{ "byteLength": self.data.len() }],
        }).to_string().into_bytes();
        head.resize(head.len().next_multiple_of(4), b' ');
        let word = |n: usize| (n as u32).to_le_bytes();
        let all = 12 + 8 + head.len() + 8 + self.data.len();
        [&b"glTF"[..], &word(2), &word(all), &word(head.len()), b"JSON", &head, &word(self.data.len()), b"BIN\0", &self.data].concat()
    }
}

#[cfg(test)]
mod tests {
    use crate::{Model, at_rest};
    use std::collections::BTreeMap;

    /// For each part, material and screen: how many triangles, their area and the middle of them, in body axes.
    fn sums(m: &Model) -> BTreeMap<(String, u8, u8), [f64; 5]> {
        let rest = at_rest(&m.parts);
        let mut sums = BTreeMap::new();
        for t in m.indices.as_chunks::<3>().0 {
            let [a, b, c] = t.map(|k| {
                let p = &m.places[k as usize];
                rest[p.owner[0] as usize].point(guns_core::v3(f64::from(p.pos[0]), f64::from(p.pos[1]), f64::from(p.pos[2])))
            });
            let owner = m.places[t[0] as usize].owner;
            let sum = sums.entry((m.parts[owner[0] as usize].name.clone(), owner[1], if owner[1] == super::SCREEN { owner[2] } else { 0 })).or_insert([0.0; 5]);
            // The turn of a triangle counts too: an area that faces up is not one that faces down.
            let face = (b - a).cross(c - a);
            for (s, v) in sum.iter_mut().zip([1.0, face.y, (a.x + b.x + c.x) / 3.0, (a.y + b.y + c.y) / 3.0, (a.z + b.z + c.z) / 3.0]) {
                *s += v;
            }
        }
        sums
    }

    #[test]
    fn what_goes_out_whole_comes_back_the_same() {
        for (name, bytes) in [("the bush plane", &include_bytes!("../../../assets/models/cub_cockpit.glb")[..]), ("the trainer's outside", include_bytes!("../../../assets/models/swift_lod0.glb"))] {
            let out = super::write(bytes, &[]).unwrap();
            let (before, after) = (Model::read(bytes).unwrap(), Model::read(&out).unwrap());
            for (a, b) in before.parts.iter().zip(&after.parts) {
                let apart = [a.rest.x - b.rest.x, a.rest.y - b.rest.y, a.rest.z - b.rest.z, a.rest.origin - b.rest.origin].map(|d| d.length());
                assert!(a.name == b.name && a.parent == b.parent && apart.iter().all(|d| *d < 1e-9), "{name}: {} became {}, {apart:?}", a.name, b.name);
                assert_eq!(a.hinge.is_some(), b.hinge.is_some(), "{name}: {}", a.name);
            }
            let (before, after) = (sums(&before), sums(&after));
            assert_eq!(before.keys().collect::<Vec<_>>(), after.keys().collect::<Vec<_>>(), "{name}");
            for ((key, a), b) in before.iter().zip(after.values()) {
                let close = a[0] == b[0] && a.iter().zip(b).skip(1).all(|(x, y)| (x - y).abs() < 1e-4 * a[0]);
                assert!(close, "{name}: {key:?} was {a:?} and is {b:?}");
            }
        }
    }
}
