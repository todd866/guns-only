//! A drawing surface from a layer that the app made.

use guns_render::wgpu;
use std::ffi::c_void;

/// # Safety
/// `layer` must be a live `CAMetalLayer`. The surface keeps its own reference to it.
#[cfg(target_vendor = "apple")]
pub unsafe fn for_layer(layer: *mut c_void) -> Result<(wgpu::Instance, wgpu::Surface<'static>), String> {
    if layer.is_null() {
        return Err("the app passed no layer".into());
    }
    let instance = instance()?;
    let target = wgpu::SurfaceTargetUnsafe::CoreAnimationLayer(layer);
    // SAFETY: promised by the caller.
    let surface = unsafe { instance.create_surface_unsafe(target) }.map_err(|e| format!("no surface for the layer: {e}"))?;
    Ok((instance, surface))
}

/// # Safety
/// None needed: there are no layers here, so it always fails.
#[cfg(not(target_vendor = "apple"))]
pub unsafe fn for_layer(_: *mut c_void) -> Result<(wgpu::Instance, wgpu::Surface<'static>), String> {
    Err("a CAMetalLayer exists only on Apple's systems".into())
}

#[cfg(all(target_vendor = "apple", not(target_abi = "sim")))]
fn instance() -> Result<wgpu::Instance, String> {
    Ok(wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle()))
}

/// Opening a device, wgpu 31.0.1 tries out a feature that makes the simulator's Metal abort the app
/// (gfx-rs/wgpu issue 11504). Its lower half skips that when told to be strict. Telling the whole of
/// it would hide the simulator's graphics card, so only the lower half is told. Delete this once a
/// release of wgpu 31 carries the fix.
#[cfg(target_abi = "sim")]
fn instance() -> Result<wgpu::Instance, String> {
    use wgpu::hal::{Instance as _, InstanceDescriptor, api::Metal};
    let descriptor = InstanceDescriptor {
        name: "guns",
        flags: wgpu::InstanceFlags::STRICT_WEBGPU_COMPLIANCE,
        memory_budget_thresholds: wgpu::MemoryBudgetThresholds::default(),
        backend_options: wgpu::BackendOptions::default(),
        telemetry: None,
        display: None,
    };
    // SAFETY: nothing else has been made from it, and it is handed straight over.
    unsafe {
        let metal = wgpu::hal::metal::Instance::init(&descriptor).map_err(|e| format!("no Metal in this simulator: {e}"))?;
        Ok(wgpu::Instance::from_hal::<Metal>(metal))
    }
}
