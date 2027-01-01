//! The device, and the few format decisions every pass has to agree on.

/// Reverse depth: 1 at the near plane, 0 at infinity. It keeps precision from the cockpit rail to
/// a ridge a hundred kilometres away.
pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
pub const DEPTH_CLEAR: f32 = 0.0;
pub const DEPTH_COMPARE: wgpu::CompareFunction = wgpu::CompareFunction::GreaterEqual;
/// Scene light before tone mapping.
pub const HDR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// What the machine can afford. Chosen once by the shell, then adjusted by measured frame time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quality {
    /// Edge smoothing samples. Multisampling, not a temporal filter, because a temporal filter
    /// smears the one thing the player is looking for: a small fast speck.
    pub samples: u32,
    /// Scene resolution as a fraction of the display's. The HUD is always drawn at full size.
    pub scale: f32,
    /// 0 for TV and phone, 1 for Mac, 2 for Ultra. Among what it decides: the sun's shadow maps are 1024 to a
    /// side at 0 and 2048 at 1.
    pub detail: u32,
    /// Something outside this crate enlarges the scene from several pictures at once: see upscale.rs.
    /// It smooths edges itself, so the scene is then drawn with one sample.
    pub upscaler: bool,
    /// The shade that things close together keep from one another: see contact.rs. It needs the scene's depth kept after
    /// the scene is drawn, which a tiled card otherwise never writes to memory.
    pub contact: bool,
}

impl Quality {
    /// Half of 4K is 1920 by 1080. More may fit, once a real Apple TV has been timed.
    pub const TV: Quality = Quality { samples: 4, scale: 0.5, detail: 0, upscaler: false, contact: false };
    pub const MAC: Quality = Quality { samples: 4, scale: 0.82, detail: 1, upscaler: false, contact: true };
    /// High-end Mac. Keep the HUD at display resolution and resolve the scene before compositing.
    pub const ULTRA: Quality = Quality { scale: 2.0, detail: 2, ..Self::MAC };

    pub(crate) fn scene_size(self, display: (u32,u32)) -> (u32,u32) {
        // Bound the largest HDR and multisample attachments even on an external 6K display.
        let scale = if self.detail >= 2 {
            self.scale.min(4096.0 / display.0.max(display.1).max(1) as f32)
        } else { self.scale };
        let scaled = |n: u32| ((n as f32 * scale).round() as u32).max(1);
        (scaled(display.0),scaled(display.1))
    }

    /// A recent iPhone, held sideways: a television's picture on a screen a third the size. The words and instruments are
    /// drawn in the phone's own pixels (three to a point: 2556 by 1179 on a 6.1-inch one), and the scene at three
    /// quarters of them, 1917 by 884: about the 1920 by 1080 a television draws, with its four samples, its 1024
    /// shadow maps and its detail. A phone has no fan, so this is where to begin and not what it must hold: the
    /// renderer lowers the scale when pictures run late, and nothing here has been timed on a phone.
    pub const PHONE: Quality = Quality { samples: 4, scale: 0.75, detail: 0, upscaler: false, contact: false };
}

pub struct Gpu {
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub quality: Quality,
    /// Whether passes can be timed on this device.
    pub timing: bool,
    /// Whether shaders can do sums in 16 bits.
    halves: bool,
    /// Winter's shader with some of its effects off, to time them.
    pub(crate) winter: Option<String>,
    /// Shader text to draw with in place of the game's own: the folder it was built from, and another like it.
    pub swap: Option<[std::path::PathBuf; 2]>,
}

#[derive(Debug)]
pub enum GpuError {
    NoAdapter(String),
    NoDevice(String),
}

impl core::fmt::Display for GpuError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            GpuError::NoAdapter(why) => write!(f, "no usable graphics device: {why}"),
            GpuError::NoDevice(why) => write!(f, "the graphics device would not start: {why}"),
        }
    }
}
impl std::error::Error for GpuError {}

impl Gpu {
    /// Offscreen comparisons only, before building the land pipelines.
    pub fn without_winter_effects(&mut self, names: &str) {
        let mut source = include_str!("shaders/land/winter.wgsl").to_owned();
        for name in names.split(',') {
            let switch = format!("const {name} = true;");
            assert!(source.lines().any(|line| line.trim() == switch), "unknown winter switch {name:?}");
            source = source.replace(&switch, &format!("const {name} = false;"));
        }
        self.winter = Some(source);
    }

    /// Open a device able to draw to `surface`, or to textures only when there is none.
    pub async fn open(
        instance: &wgpu::Instance,
        surface: Option<&wgpu::Surface<'_>>,
        quality: Quality,
    ) -> Result<Gpu, GpuError> {
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: surface,
                ..Default::default()
            })
            .await
            .map_err(|e| GpuError::NoAdapter(e.to_string()))?;
        let wanted = wgpu::Features::TIMESTAMP_QUERY
            | wgpu::Features::FLOAT32_FILTERABLE
            | wgpu::Features::SHADER_F16
            | wgpu::Features::TEXTURE_COMPRESSION_ASTC;
        let features = adapter.features() & wanted;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("guns"),
                required_features: features,
                // A simulated Apple TV offers a little less than the usual in one place.
                required_limits: wgpu::Limits::default().or_worse_values_from(&adapter.limits()),
                ..Default::default()
            })
            .await
            .map_err(|e| GpuError::NoDevice(e.to_string()))?;
        let timing = features.contains(wgpu::Features::TIMESTAMP_QUERY);
        let halves = features.contains(wgpu::Features::SHADER_F16);
        let mut gpu = Gpu { adapter, device, queue, quality, timing, halves, winter: None, swap: None };
        if quality.upscaler {
            gpu.expect_scaler();
        }
        Ok(gpu)
    }

    /// Something outside this crate will enlarge the scene: see upscale.rs. It smooths edges itself, so
    /// each pixel is drawn once. Call this before the renderer is made.
    pub fn expect_scaler(&mut self) {
        self.quality = Quality { samples: 1, upscaler: true, ..self.quality };
    }

    /// The first part of a shader that uses `half` and its vectors: 16 bits where the card has them,
    /// and 32 where it has not.
    pub fn halves_wgsl(&self) -> &'static str {
        if self.halves {
            "enable f16;\nalias half = f16;\nalias half2 = vec2<f16>;\nalias half3 = vec3<f16>;\nalias half4 = vec4<f16>;\n"
        } else {
            "alias half = f32;\nalias half2 = vec2f;\nalias half3 = vec3f;\nalias half4 = vec4f;\n"
        }
    }

    /// Some shaders read textures only where the detail will be seen. A size of detail chosen at the edge of
    /// such a place may be a step off, which nobody sees, but browsers refuse the whole shader unless told
    /// that it is meant.
    pub fn shader(&self, label: &str, parts: &[&str]) -> wgpu::ShaderModule {
        self.shader_in(true, label, parts)
    }

    /// A shader for thick air, which looks whether it is in any, or one for open air, which cannot: see [`InAir`].
    pub fn shader_in(&self, thick: bool, label: &str, parts: &[&str]) -> wgpu::ShaderModule {
        self.device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(label),
            source: wgpu::ShaderSource::Wgsl(format!("diagnostic(off, derivative_uniformity);\n{}\nconst THICK = {thick};\n", self.swapped(parts.concat())).into()),
        })
    }

    fn swapped(&self, mut text: String) -> String {
        let Some([built, other]) = &self.swap else { return text };
        let mut left = vec![built.clone()];
        while let Some(dir) = left.pop() {
            for f in std::fs::read_dir(dir).expect("the shaders this was built from").map(|f| f.unwrap().path()) {
                if f.is_dir() { left.push(f); continue; }
                let read = |p: &std::path::Path| std::fs::read_to_string(p).expect("a shader");
                let (old, new) = (read(&f), read(&other.join(f.strip_prefix(built).unwrap())));
                if old != new { text = text.replace(&old, &new); }
            }
        }
        text
    }

    /// Something to draw into. With several samples a pixel it never leaves the card's own tile memory:
    /// it must be cleared when a pass begins and thrown away, or resolved, when it ends.
    pub fn target(&self, label: &str, size: (u32, u32), format: wgpu::TextureFormat, samples: u32) -> Target {
        self.target_for(label, size, format, samples, if samples == 1 { wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC } else { memoryless() })
    }

    /// The same, of any number of samples, for a later pass to read.
    pub fn target_read(&self, label: &str, size: (u32, u32), format: wgpu::TextureFormat, samples: u32) -> Target {
        self.target_for(label, size, format, samples, wgpu::TextureUsages::TEXTURE_BINDING)
    }

    fn target_for(&self, label: &str, size: (u32, u32), format: wgpu::TextureFormat, samples: u32, sampled: wgpu::TextureUsages) -> Target {
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width: size.0.max(1), height: size.1.max(1), depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: samples,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | sampled,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&Default::default());
        Target { texture, view }
    }

    /// A texture that compute shaders write and every later pass reads.
    pub fn canvas(&self, label: &str, size: (u32, u32), format: wgpu::TextureFormat) -> Target {
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&Default::default());
        Target { texture, view }
    }
}

/// How to ask for a target that stays in tile memory. wgpu passes the request on to a browser as it
/// is, and one that has not heard of it would refuse the texture.
#[cfg(target_arch = "wasm32")]
fn memoryless() -> wgpu::TextureUsages {
    let look = |inside: &js_sys::Object, name: &str| js_sys::Reflect::get(inside, &name.into()).unwrap_or_default();
    let usages = look(&js_sys::global(), "GPUTextureUsage");
    let known = usages.is_object() && !look(&usages.into(), "TRANSIENT_ATTACHMENT").is_undefined();
    if known { wgpu::TextureUsages::TRANSIENT_ATTACHMENT } else { wgpu::TextureUsages::empty() }
}

#[cfg(not(target_arch = "wasm32"))]
fn memoryless() -> wgpu::TextureUsages {
    // A simulated Apple TV has no tile memory to keep it in.
    if cfg!(target_abi = "sim") { wgpu::TextureUsages::empty() } else { wgpu::TextureUsages::TRANSIENT_ATTACHMENT }
}

/// Pipelines that fill much of the picture, for open air and for thick: a scene with a blanket of cloud or with deep
/// snow. The second kind is made when a scene first needs it, and both are kept from then on.
pub struct InAir<T> {
    now: T,
    other: Option<T>,
    thick: bool,
}

impl<T> InAir<T> {
    /// `make` is told whether the air is thick.
    pub fn open(make: impl FnOnce(bool) -> T) -> InAir<T> {
        InAir { now: make(false), other: None, thick: false }
    }

    pub fn suit(&mut self, thick: bool, make: impl FnOnce(bool) -> T) {
        if self.thick != thick {
            let next = self.other.take().unwrap_or_else(|| make(thick));
            self.other = Some(std::mem::replace(&mut self.now, next));
            self.thick = thick;
        }
    }
}

impl<T> std::ops::Deref for InAir<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.now
    }
}

pub struct Target {
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_of_air_is_made_once_and_only_when_it_comes() {
        let made = std::cell::RefCell::new(Vec::new());
        let make = |thick: bool| {
            made.borrow_mut().push(thick);
            thick
        };
        let mut drawn = InAir::open(make);
        for thick in [false, true, true, false, true, false] {
            drawn.suit(thick, make);
            assert_eq!(*drawn, thick);
        }
        assert_eq!(*made.borrow(), [false, true]);
    }
}

#[test]
fn ultra_bounds_supersampling_without_changing_standard_sizes() {
    let display = (1920,1080);
    assert_eq!(Quality::ULTRA.scene_size(display), (3840,2160));
    assert_eq!(Quality::ULTRA.scene_size((6144,3456)), (4096,2304));
    assert_eq!(Quality::ULTRA.scene_size((1080,1920)), (2160,3840));
    assert_eq!(Quality::MAC.scene_size(display), (1574,886));
    assert_eq!(Quality::TV.scene_size(display), (960,540));
}
