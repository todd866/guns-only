//! Enlarges the scene with MetalFX, which gathers detail from several pictures. It needs a Mac with
//! Apple silicon and macOS 13. Everywhere else this crate compiles to nothing and says so.
//!
//! ```ignore
//! let mut gpu = pollster::block_on(Gpu::open(&instance, Some(&surface), Quality { scale: 0.6, ..Quality::MAC }))?;
//! if guns_metalfx::supported(&gpu) {
//!     gpu.expect_scaler();              // before the renderer is made
//! }
//! let mut renderer = Renderer::new(gpu, format, display);
//! let mut scaler = Scaler::default();
//! // each frame, in place of renderer.draw(&scene, &output):
//! guns_metalfx::draw(&mut renderer, &mut scaler, &scene, &output);
//! ```
//!
//! Without `expect_scaler`, `draw` is just `Renderer::draw`, which enlarges by itself.

use guns_render::{Renderer, Scene, wgpu};

#[cfg(target_os = "macos")]
mod metal;
#[cfg(target_os = "macos")]
pub use metal::{Scaler, supported};

#[cfg(not(target_os = "macos"))]
mod nothing {
    use guns_render::{Gpu, Upscale};

    use crate::Signs;

    pub fn supported(_: &Gpu) -> bool {
        false
    }

    #[derive(Default)]
    pub struct Scaler {
        pub signs: Signs,
    }

    impl Scaler {
        pub fn enlarge(&mut self, _: &Upscale<'_>) -> bool {
            false
        }
    }
}
#[cfg(not(target_os = "macos"))]
pub use nothing::{Scaler, supported};

/// Which way round MetalFX counts. Apple says that the offset is where in the pixel the scene was
/// sampled, which is the opposite of how far the picture was shifted. It does not say which way motion
/// points. `guns metalfx` tries all four and tells which is right.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Signs {
    /// Times our shift, to give MetalFX's offset.
    pub offset: f32,
    /// Times our motion, which points to where things were.
    pub motion: f32,
}

impl Default for Signs {
    fn default() -> Signs {
        Signs { offset: -1.0, motion: 1.0 }
    }
}

/// Draw a picture, enlarged by MetalFX if the renderer was made for it.
pub fn draw(renderer: &mut Renderer, scaler: &mut Scaler, scene: &Scene<'_>, output: &wgpu::TextureView) {
    if !renderer.gpu.quality.upscaler {
        return renderer.draw(scene, output);
    }
    let enlarged = renderer.draw_scene(scene).is_some_and(|up| scaler.enlarge(&up));
    if !enlarged {
        renderer.enlarge_plainly();
    }
    renderer.finish(scene, output);
}
