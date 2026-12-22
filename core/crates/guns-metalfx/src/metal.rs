//! The part that talks to Metal. wgpu lends its own textures and queue, so nothing is copied.
//!
//! Order is kept without any locks: the scene, this and the finish are handed to one Metal queue in
//! turn, and Metal itself makes each wait for the textures the one before writes.

use guns_render::wgpu::hal::api::Metal;
use guns_render::{Gpu, Upscale};
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_metal::{MTLCommandBuffer, MTLCommandQueue, MTLPixelFormat};
use objc2_metal_fx::{MTLFXTemporalScaler, MTLFXTemporalScalerBase, MTLFXTemporalScalerDescriptor};

use crate::Signs;

type Effect = Retained<ProtocolObject<dyn MTLFXTemporalScaler>>;

/// Whether this Mac has MetalFX's temporal scaler.
pub fn supported(gpu: &Gpu) -> bool {
    // SAFETY: the device is only asked a question, and outlives the asking.
    unsafe { gpu.device.as_hal::<Metal>().is_some_and(|d| MTLFXTemporalScalerDescriptor::supportsDevice(d.raw_device())) }
}

#[derive(Default)]
pub struct Scaler {
    pub signs: Signs,
    /// Made for one size of scene and display, and made again when either changes.
    made: Option<(Sizes, Effect)>,
}

type Sizes = [u32; 4];

impl Scaler {
    /// Fill `up.enlarged`. False if MetalFX would not start, and then nothing was written.
    pub fn enlarge(&mut self, up: &Upscale<'_>) -> bool {
        let sizes = [up.color.width(), up.color.height(), up.enlarged.width(), up.enlarged.height()];
        let fresh = self.made.as_ref().is_none_or(|(made_for, _)| *made_for != sizes);
        if fresh {
            self.made = make(up.gpu, sizes).map(|effect| (sizes, effect));
        }
        let Some((_, effect)) = &self.made else { return false };
        // SAFETY: wgpu's textures are borrowed for the length of this call, and Metal keeps the ones a
        // command buffer uses alive until it is done with them. They have the sizes and formats the
        // effect was made for. Nothing of wgpu's is destroyed or left in a state it does not expect.
        unsafe {
            let [Some(color), Some(depth), Some(motion), Some(enlarged)] = [up.color, up.depth, up.motion, up.enlarged].map(|t| t.as_hal::<Metal>()) else {
                return false;
            };
            effect.setColorTexture(Some(color.raw_handle()));
            effect.setDepthTexture(Some(depth.raw_handle()));
            effect.setMotionTexture(Some(motion.raw_handle()));
            effect.setOutputTexture(Some(enlarged.raw_handle()));
            effect.setDepthReversed(true);
            effect.setJitterOffsetX(up.shift[0] * self.signs.offset);
            effect.setJitterOffsetY(up.shift[1] * self.signs.offset);
            // Our motion is already in pixels of the scene.
            effect.setMotionVectorScaleX(self.signs.motion);
            effect.setMotionVectorScaleY(self.signs.motion);
            effect.setReset(up.fresh || fresh);

            let Some(queue) = up.gpu.queue.as_hal::<Metal>() else { return false };
            let Some(commands) = queue.as_raw().commandBuffer() else { return false };
            effect.encodeToCommandBuffer(&commands);
            commands.commit();
        }
        true
    }
}

fn make(gpu: &Gpu, [width, height, display_width, display_height]: Sizes) -> Option<Effect> {
    // SAFETY: the description is plain numbers, all in the ranges Metal allows for these textures, and
    // the formats are those of upscale.rs in guns-render.
    unsafe {
        let device = gpu.device.as_hal::<Metal>()?;
        let d = MTLFXTemporalScalerDescriptor::new();
        d.setColorTextureFormat(MTLPixelFormat::RGBA16Float);
        d.setDepthTextureFormat(MTLPixelFormat::Depth32Float);
        d.setMotionTextureFormat(MTLPixelFormat::RG16Float);
        d.setOutputTextureFormat(MTLPixelFormat::RGBA16Float);
        d.setInputWidth(width as usize);
        d.setInputHeight(height as usize);
        d.setOutputWidth(display_width as usize);
        d.setOutputHeight(display_height as usize);
        // The scene has not been exposed yet, so let MetalFX judge its brightness for itself.
        d.setAutoExposureEnabled(true);
        d.newTemporalScalerWithDevice(device.raw_device())
    }
}
