//! The opaque cockpit is within arm's reach. Draw it into the display pass
//! at the pilot's resolution. The ground and sky can still run cheaper.
use super::Finish;
use crate::gpu::{DEPTH_CLEAR, DEPTH_FORMAT, Gpu, InAir, Target};
use crate::{Jets, Quality, wiring};
use wgpu::{BindGroup, BindGroupLayout, RenderPipeline, TextureFormat, TextureView};

struct Surfaces {
    size: (u32,u32),
    colour: Target,
    depth: Target,
}

pub(super) struct Deck {
    format: TextureFormat,
    outside: RenderPipeline,
    solid: InAir<RenderPipeline>,
    surfaces: Option<Surfaces>,
    pub(super) active: bool,
}

// A temporal scaler owns the motion and depth of every surface. Split
// screens cannot resolve one pane over a neighbouring player's pixels.
fn supported(q: Quality, format: TextureFormat) -> bool {
    use TextureFormat::*;
    !q.upscaler && q.samples == 4 && matches!(format,Rgba8UnormSrgb|Bgra8UnormSrgb|Rgba8Unorm|Bgra8Unorm)
}

fn use_deck(seated: bool, enlarging: bool, panes: usize, (w,h): (u32,u32)) -> bool {
    // Limit the size on systems without transient attachment support.
    seated && enlarging && panes <= 1 && w>0 && h>0 && u64::from(w)*u64::from(h) <= 4096*2160
}

impl Finish {
    pub(crate) fn suit_deck(&mut self, gpu: &Gpu, frame: &BindGroupLayout, jets: &Jets, thick: bool) {
        if let Some(deck) = &mut self.deck {
            deck.solid.suit(thick,|air| jets.deck_pipeline(gpu,frame,&self.fixed.develop_layout,deck.format,air));
        }
    }

    /// Make this decision once, after aircraft placement. A streamed cockpit
    /// must have its parts and shadow map before the second pass can use it.
    pub(crate) fn prepare_deck(&mut self, gpu: &Gpu, jets: &Jets, panes: usize) {
        let Some(deck) = &mut self.deck else { return };
        let s = &self.seen.sized;
        deck.active = use_deck(jets.jet_deck(),s.enlarge.is_some(),panes,s.display);
        if deck.active {
            deck.surfaces.get_or_insert_with(|| Surfaces {
                size: s.display,
                colour: gpu.target("pilot's view",s.display,deck.format,gpu.quality.samples),
                depth: gpu.target("flight deck depth",s.display,DEPTH_FORMAT,gpu.quality.samples),
            });
        }
    }
}

impl Finish {
    /// Whether the cockpit is drawn once more after the world.
    pub(crate) fn draws_deck(&self) -> bool {
        self.deck.as_ref().is_some_and(|d| d.active)
    }
}

impl Deck {
    pub(super) fn new(gpu: &Gpu, format: TextureFormat, frame: &BindGroupLayout, jets: &Jets,
                      develop: &BindGroupLayout, enlarge: &BindGroupLayout, shader: &wgpu::ShaderModule) -> Option<Self> {
        if !supported(gpu.quality,format) { return None; }
        let outside = wiring::full_screen(&gpu.device, "outside the cockpit",shader,"fs",&[enlarge],&[format],
                                          Some((crate::behind_everything(),gpu.quality.samples)));
        let solid = InAir::open(|air| jets.deck_pipeline(gpu,frame,develop,format,air));
        Some(Self { format, outside, solid, surfaces:None, active:false })
    }

    pub(super) fn resize(&mut self, size: (u32,u32)) {
        self.active = false;
        if self.surfaces.as_ref().is_some_and(|t| t.size != size) { self.surfaces = None; }
    }

    pub(super) fn draw(&self, encoder: &mut wgpu::CommandEncoder, frame: &BindGroup, jets: &Jets,
                       develop: &BindGroup, picture: &BindGroup, output: &TextureView) {
        let t = self.surfaces.as_ref().expect("prepared flight deck");
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("cockpit and view"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view:&t.colour.view, resolve_target:Some(output), depth_slice:None,
                ops:wgpu::Operations { load:wgpu::LoadOp::Clear(wgpu::Color::BLACK), store:wgpu::StoreOp::Discard },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view:&t.depth.view,
                depth_ops:Some(wgpu::Operations { load:wgpu::LoadOp::Clear(DEPTH_CLEAR), store:wgpu::StoreOp::Discard }),
                stencil_ops:None,
            }),
            ..Default::default()
        });
        pass.set_bind_group(0,frame,&[]);
        pass.set_bind_group(3,develop,&[]);
        jets.draw_deck(&mut pass,&self.solid);
        // The outside picture includes the canopy and combiner transmission.
        // Resolve at the silhouette only after filling the uncovered samples.
        pass.set_pipeline(&self.outside);
        pass.set_bind_group(0,picture,&[]);
        pass.draw(0..3,0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_native_pass_requires_a_complete_single_reduced_jet_view() {
        let pixels = (2560,1664);
        assert!(use_deck(true,true,1,pixels));
        assert!(use_deck(true,true,0,(3840,2160)));
        for (loaded,small,n,size) in [(false,true,1,pixels),(true,false,1,pixels),(true,true,2,pixels),
                                     (true,true,1,(0,400)),(true,true,1,(7680,4320))] {
            assert!(!use_deck(loaded,small,n,size));
        }
        let fmt = TextureFormat::Bgra8UnormSrgb;
        for q in [Quality::PHONE,Quality::TV,Quality::MAC] {
            assert!(supported(q,fmt));
            assert!(!supported(Quality { samples:1, ..q },fmt));
            assert!(!supported(Quality { upscaler:true, ..q },fmt));
            assert!(!supported(q,TextureFormat::Rgba32Float));
        }
    }
}
