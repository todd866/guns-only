//! Reads binary glTF: the parts of it that our own model scripts write, and an honest error for
//! anything else.

use guns_core::{V3, v3};
use serde::Deserialize;

#[derive(Clone, Debug, PartialEq)]
pub struct ModelError(pub String);

impl core::fmt::Display for ModelError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for ModelError {}

pub fn fault<T>(why: impl Into<String>) -> Result<T, ModelError> {
    Err(ModelError(why.into()))
}

/// The scene description and the block of numbers it points into. Everything is still in glTF axes.
pub struct Glb<'a> {
    pub scene: Scene,
    data: &'a [u8],
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Scene {
    #[serde(default)]
    pub nodes: Vec<Node>,
    #[serde(default)]
    pub meshes: Vec<Mesh>,
    #[serde(default)]
    pub materials: Vec<Material>,
    #[serde(default)]
    accessors: Vec<Accessor>,
    #[serde(default)]
    buffer_views: Vec<View>,
    #[serde(default)]
    extensions_required: Vec<String>,
    #[serde(default)]
    pub extras: SceneExtras,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SceneExtras {
    pub shade_fingerprint: Option<String>,
}

#[derive(Deserialize)]
pub struct Node {
    #[serde(default)]
    pub name: String,
    pub mesh: Option<usize>,
    #[serde(default)]
    pub children: Vec<usize>,
    #[serde(default)]
    pub translation: [f64; 3],
    /// x, y, z, w.
    #[serde(default = "no_turn")]
    pub rotation: [f64; 4],
    #[serde(default = "full_size")]
    pub scale: [f64; 3],
    #[serde(default)]
    pub extras: Extras,
}

fn no_turn() -> [f64; 4] {
    [0.0, 0.0, 0.0, 1.0]
}
fn full_size() -> [f64; 3] {
    [1.0; 3]
}

/// What the model scripts say about a moving part.
#[derive(Deserialize, Default)]
pub struct Extras {
    pub axis: Option<[f64; 3]>,
    /// Places are stored as shares of this, in two bytes each instead of four.
    pub size: Option<f64>,
    #[serde(default)]
    pub min_deg: f64,
    #[serde(default)]
    pub max_deg: f64,
    /// A few cockpit controls turn two ways.
    pub axis2: Option<[f64; 3]>,
    #[serde(default)]
    pub min2_deg: f64,
    #[serde(default)]
    pub max2_deg: f64,
}

#[derive(Deserialize)]
pub struct Mesh {
    pub primitives: Vec<Primitive>,
}

#[derive(Deserialize)]
pub struct Primitive {
    pub attributes: Attributes,
    pub indices: Option<usize>,
    pub material: Option<usize>,
}

#[derive(Deserialize)]
pub struct Attributes {
    #[serde(rename = "POSITION")]
    pub position: usize,
    #[serde(rename = "NORMAL")]
    pub normal: usize,
    #[serde(rename = "TEXCOORD_0")]
    pub uv: Option<usize>,
    #[serde(rename = "_SHADE")]
    pub shade: Option<usize>,
    /// Daylight: see `shade::daylight`.
    #[serde(rename = "_SEEN")]
    pub seen: Option<usize>,
    #[serde(rename = "_SECOND")]
    pub second: Option<usize>,
}

#[derive(Deserialize)]
pub struct Material {
    #[serde(default)]
    pub name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Accessor {
    buffer_view: usize,
    #[serde(default)]
    byte_offset: usize,
    component_type: u32,
    count: usize,
    #[serde(rename = "type")]
    shape: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct View {
    #[serde(default)]
    byte_offset: usize,
    byte_length: usize,
    byte_stride: Option<usize>,
}

const MAGIC: u32 = 0x4654_6c67;
const JSON: u32 = 0x4e4f_534a;
const BINARY: u32 = 0x004e_4942;
const U8: u32 = 5121;
const U16: u32 = 5123;
const U32: u32 = 5125;
const I8: u32 = 5120;
const I16: u32 = 5122;
const F32: u32 = 5126;

impl<'a> Glb<'a> {
    pub fn read(bytes: &'a [u8]) -> Result<Glb<'a>, ModelError> {
        let word = |at: usize| bytes.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
        if word(0) != Some(MAGIC) || word(4) != Some(2) {
            return fault("not a binary glTF 2 file");
        }
        let (mut scene, mut data, mut at) = (None, &bytes[..0], 12);
        while let (Some(length), Some(kind)) = (word(at), word(at + 4)) {
            let Some(chunk) = bytes.get(at + 8..at + 8 + length as usize) else {
                return fault("the file is cut short");
            };
            match kind {
                JSON => scene = Some(serde_json::from_slice::<Scene>(chunk).map_err(|e| ModelError(format!("bad description: {e}")))?),
                BINARY => data = chunk,
                _ => {}
            }
            at += 8 + length as usize;
        }
        let Some(scene) = scene else { return fault("no scene in the file") };
        if !scene.extensions_required.is_empty() {
            return fault(format!("needs glTF extensions: {}", scene.extensions_required.join(", ")));
        }
        Ok(Glb { scene, data })
    }

    /// Rows of `N` floats, or of whole numbers that stand for shares of the most they can be.
    pub fn floats<const N: usize>(&self, accessor: usize) -> Result<Vec<[f32; N]>, ModelError> {
        let shape = ["SCALAR", "VEC2", "VEC3", "VEC4"][N - 1];
        let two = |b: &[u8], i: usize| [b[2 * i], b[2 * i + 1]];
        match self.scene.accessors.get(accessor).map(|a| a.component_type) {
            Some(I8) => return self.rows(accessor, I8, shape, N, |b| core::array::from_fn(|i| f32::from(b[i] as i8) / 127.0)),
            Some(I16) => return self.rows(accessor, I16, shape, 2 * N, |b| core::array::from_fn(|i| f32::from(i16::from_le_bytes(two(b, i))) / 32_767.0)),
            Some(U16) => return self.rows(accessor, U16, shape, 2 * N, |b| core::array::from_fn(|i| f32::from(u16::from_le_bytes(two(b, i))) / 65_535.0)),
            _ => {}
        }
        self.rows(accessor, F32, shape, 4 * N, |b| core::array::from_fn(|i| f32::from_le_bytes([b[4 * i], b[4 * i + 1], b[4 * i + 2], b[4 * i + 3]])))
    }

    pub fn directions(&self, accessor: usize) -> Result<Vec<V3>, ModelError> {
        Ok(self.floats::<3>(accessor)?.into_iter().map(|[x, y, z]| v3(x as f64, y as f64, z as f64)).collect())
    }

    pub fn bytes(&self, accessor: usize) -> Result<Vec<u8>, ModelError> {
        self.rows(accessor, U8, "SCALAR", 1, |b| b[0])
    }

    /// Four small numbers with a sign for each corner.
    pub fn quads(&self, accessor: usize) -> Result<Vec<[i8; 4]>, ModelError> {
        self.rows(accessor, I8, "VEC4", 4, |b| [b[0] as i8, b[1] as i8, b[2] as i8, b[3] as i8])
    }

    pub(crate) fn component_type(&self, accessor: usize) -> Option<u32> {
        self.scene.accessors.get(accessor).map(|a| a.component_type)
    }

    pub fn indices(&self, accessor: usize) -> Result<Vec<u32>, ModelError> {
        match self.scene.accessors.get(accessor).map(|a| a.component_type) {
            Some(U8) => self.rows(accessor, U8, "SCALAR", 1, |b| b[0] as u32),
            Some(U16) => self.rows(accessor, U16, "SCALAR", 2, |b| u16::from_le_bytes([b[0], b[1]]) as u32),
            _ => self.rows(accessor, U32, "SCALAR", 4, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])),
        }
    }

    fn rows<T>(&self, accessor: usize, component: u32, shape: &str, size: usize, read: impl Fn(&[u8]) -> T) -> Result<Vec<T>, ModelError> {
        let Some(a) = self.scene.accessors.get(accessor) else { return fault("a missing table of numbers") };
        if a.component_type != component || a.shape != shape {
            return fault(format!("expected {shape} of type {component}, found {} of type {}", a.shape, a.component_type));
        }
        let Some(view) = self.scene.buffer_views.get(a.buffer_view) else { return fault("a missing block of numbers") };
        let Some(block) = self.data.get(view.byte_offset..view.byte_offset + view.byte_length) else { return fault("the file is cut short") };
        let stride = view.byte_stride.unwrap_or(size);
        (0..a.count)
            .map(|i| {
                let at = a.byte_offset + i * stride;
                block.get(at..at + size).map(&read).ok_or_else(|| ModelError("a table of numbers runs off its end".into()))
            })
            .collect()
    }
}
