//! Puts what [`Jets::prepare`] decided onto the graphics card.

use crate::jets::cockpit::{Cockpit, Inside};
use crate::jets::hangar::Shape;
use crate::jets::{Draw, Jets};
use guns_core::JetKind;
use std::ops::Range;

impl Jets {
    /// The shadow maps, the outlines for shadows on the ground, and the little pictures of far jets.
    pub fn before_scene(&self, encoder: &mut wgpu::CommandEncoder, frame: &wgpu::BindGroup) {
        if let Some(cab) = &self.cab {
            cab.render_dials(encoder);
        }
        let has_car_caster = self.car_body.is_some() && self.car_draws.iter().any(|d| d.caster_slot.is_some());
        if !self.casters.is_empty() || self.seated().is_some() || self.seated_cab.is_some() || has_car_caster {
            let mut pass = self.sun_map.pass(encoder);
            pass.set_bind_group(0, frame, &[]);
            pass.set_bind_group(1, &self.caster_group, &[]);
            pass.set_pipeline(&self.pipelines.caster);
            for (slot, draw) in &self.casters {
                self.sun_map.aim(&mut pass, *slot);
                let shape = self.shape(draw);
                shape.bind(&mut pass);
                pass.draw_indexed(shape.model.solid.clone(), 0, draw.row..draw.row + 1);
            }
            if let Some(car_body) = &self.car_body {
                for draw in &self.car_draws {
                    if let Some(slot) = draw.caster_slot {
                        self.sun_map.aim(&mut pass, slot);
                        let shape = &car_body.levels[draw.level];
                        shape.bind(&mut pass);
                        pass.draw_indexed(shape.model.solid.clone(), 0, draw.row..draw.row + 1);
                    }
                }
            }
            if let Some((inside, cockpit)) = self.seated() {
                self.sun_map.aim(&mut pass, 0);
                cockpit.shape.bind(&mut pass);
                pass.draw_indexed(cockpit.shape.model.solid.clone(), 0, inside.cockpit..inside.cockpit + 1);
            } else if let Some((seated, cab)) = self.seated_cab.as_ref().zip(self.cab.as_ref()) {
                self.sun_map.aim(&mut pass, 0);
                cab.cockpit.shape.bind(&mut pass);
                pass.draw_indexed(cab.cockpit.shape.model.solid.clone(), 0, seated.row..seated.row + 1);
            }
        }
        if !self.low.is_empty() {
            {
                let mut pass = self.ground.pass(encoder);
                pass.set_bind_group(0, frame, &[]);
                pass.set_bind_group(1, &self.caster_group, &[]);
                pass.set_pipeline(&self.pipelines.outline);
                for (draw, channel) in &self.low {
                    self.ground.aim(&mut pass, *channel);
                    let shape = self.shape(draw);
                    shape.bind(&mut pass);
                    pass.draw_indexed(shape.model.solid.clone(), 0, draw.shadow..draw.shadow + 1);
                }
            }
            self.ground.blur(encoder);
        }
        if !self.far.is_empty() {
            let mut pass = self.sheet.pass(encoder);
            pass.set_bind_group(0, frame, &[]);
            for (tile, draw) in &self.far {
                self.sheet.aim(&mut pass, *tile);
                let one = core::slice::from_ref(draw);
                self.draw_shapes(&mut pass, &self.pipelines.lit.solid, one, |s| s.model.solid.clone());
                self.draw_glass(&mut pass, one);
                self.draw_flames(&mut pass, one);
            }
        }
    }

    pub(crate) fn jet_deck(&self) -> bool {
        self.inside.as_ref().is_some_and(|inside| crate::jets::cockpit::has_deck(inside.kind))
    }

    /// The panel, combiner mounts and canopy rails share the close depth range.
    /// The scene meters them at the same resolution as the world. The
    /// display pass can then redraw the real surfaces at their final size.
    pub(crate) fn draw_deck(&self, pass: &mut wgpu::RenderPass<'_>, pipeline: &wgpu::RenderPipeline) {
        self.draw_cockpit(pass, pipeline, |s| s.model.solid.clone());
        // The Fighter cockpit carries its own interior canopy bow, mirrors and sealed rails;
        // skip drawing the exterior two-seat canopy frame solid (keep its canopy glass in draw_clear).
        if let Some(inside) = self.inside.as_ref().filter(|i| i.kind != JetKind::F15EX)
            && let Some(shell) = inside.shell.as_ref()
        {
            for frame in [&shell.canopy, &shell.seal] {
                self.draw_shapes(pass, pipeline, core::slice::from_ref(frame), |s| s.model.canopy.clone());
            }
        }
    }

    /// Everything that hides what is behind it. `again` when the cockpit will be drawn once more, at the size of the display.
    pub fn draw_solid(&self, pass: &mut wgpu::RenderPass<'_>, again: bool) {
        if let Some((_, cockpit)) = self.seated() {
            self.draw_deck(pass, cockpit.under.as_ref().filter(|_| again).unwrap_or(&cockpit.solid));
        }
        if let Some(cab) = &self.cab { self.draw_cab(pass, &cab.cockpit.solid, |s| s.model.solid.clone()); }
        self.draw_car_bodies(pass, &self.pipelines.lit.car_solid, |s| s.model.solid.clone());
        self.draw_traffic(pass, &self.pipelines.lit.traffic_solid, |s| s.model.solid.clone());
        let (ships, aircraft): (Vec<Draw>, Vec<Draw>) = self.near.iter().cloned().partition(|d| self.hangar.aircraft[d.aircraft].kind == JetKind::Ship);
        self.draw_shapes(pass, &self.pipelines.lit.solid, &aircraft, |s| s.model.solid.clone());
        if !ships.is_empty() {
            pass.set_bind_group(3, &self.ground.group, &[]);
            self.draw_shapes(pass, &self.pipelines.lit.deck, &ships, |s| s.model.solid.clone());
        }
    }

    /// Glass and flames, which need the sky and the ground to be there already, and the little
    /// pictures of far jets.
    pub fn draw_clear(&self, pass: &mut wgpu::RenderPass<'_>) {
        self.sheet.show(pass, &self.pipelines.small);
        self.draw_glass(pass, &self.near);
        if self.vapours.len() > 0 {
            pass.set_pipeline(&self.pipelines.vapour);
            pass.set_bind_group(1, &self.vapour_group, &[]);
            pass.draw(0..4, 0..self.vapours.len() * self.slices);
        }
        self.draw_flames(pass, &self.near);
        if self.lamps.len() > 0 {
            pass.set_pipeline(&self.pipelines.lamp);
            pass.set_bind_group(1, &self.lamp_group, &[]);
            pass.draw(0..4, 0..self.lamps.len());
        }
        if self.discs.len() > 0 {
            pass.set_pipeline(&self.pipelines.disc);
            pass.set_bind_group(1, &self.disc_group, &[]);
            pass.draw(0..48 * 6, 0..self.discs.len());
        }
        if let Some(shell) = self.inside.as_ref().and_then(|i| i.shell.as_ref()) {
            self.draw_shapes(pass, &self.pipelines.lit.canopy, core::slice::from_ref(&shell.canopy), |s| s.model.glass.clone());
            self.draw_cockpit(pass, &self.pipelines.lit.tint, |s| s.model.glass.clone());
            self.draw_cockpit(pass, &self.pipelines.lit.glint, |s| s.model.glass.clone());
        } else {
            self.draw_cockpit(pass, &self.pipelines.lit.canopy, |s| s.model.glass.clone());
        }
        self.draw_cab(pass, &self.pipelines.lit.canopy, |s| s.model.glass.clone());
        self.draw_car_bodies(pass, &self.pipelines.lit.car_tint, |s| s.model.glass.clone());
        self.draw_car_bodies(pass, &self.pipelines.lit.car_glint, |s| s.model.glass.clone());
        self.draw_traffic(pass, &self.pipelines.lit.traffic_glass, |s| s.model.glass.clone());
    }

    fn draw_traffic(&self, pass: &mut wgpu::RenderPass<'_>, pipeline: &wgpu::RenderPipeline, range: impl Fn(&Shape) -> Range<u32>) {
        let Some(tc) = &self.traffic_cars else { return };
        if tc.batches.is_empty() {
            return;
        }
        pass.set_pipeline(pipeline);
        pass.set_bind_group(1, &tc.group, &[]);
        pass.set_bind_group(2, &tc.skin, &[]);
        for batch in &tc.batches {
            let shape = &tc.shapes[batch.kind][batch.lod];
            let span = range(shape);
            if !span.is_empty() && !batch.instances.is_empty() {
                shape.bind(pass);
                pass.draw_indexed(span, 0, batch.instances.clone());
            }
        }
    }

    fn draw_car_bodies(&self, pass: &mut wgpu::RenderPass<'_>, pipeline: &wgpu::RenderPipeline, range: impl Fn(&Shape) -> Range<u32>) {
        let Some(car_body) = &self.car_body else { return };
        if self.car_draws.is_empty() {
            return;
        }
        pass.set_pipeline(pipeline);
        pass.set_bind_group(1, &self.scene_group, &[]);
        pass.set_bind_group(2, &car_body.skin, &[]);
        for draw in &self.car_draws {
            let shape = &car_body.levels[draw.level];
            let span = range(shape);
            if !span.is_empty() {
                shape.bind(pass);
                pass.draw_indexed(span, 0, draw.row..draw.row + 1);
            }
        }
    }

    fn draw_cab(&self, pass: &mut wgpu::RenderPass<'_>, pipeline: &wgpu::RenderPipeline, range: impl Fn(&Shape) -> Range<u32>) {
        if let Some((seated, cab)) = self.seated_cab.as_ref().zip(self.cab.as_ref()) {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(1, &cab.scene_group, &[]);
            pass.set_bind_group(2, &cab.cockpit.skin, &[]);
            cab.cockpit.shape.bind(pass);
            pass.draw_indexed(range(&cab.cockpit.shape), 0, seated.row..seated.row + 1);
        }
    }

    /// The cockpit the camera sits in.
    pub(super) fn seated(&self) -> Option<(&Inside, &Cockpit)> {
        let inside = self.inside.as_ref()?;
        Some((inside, &self.cockpits.iter().find(|c| c.0 == inside.kind)?.1))
    }

    fn draw_cockpit(&self, pass: &mut wgpu::RenderPass<'_>, pipeline: &wgpu::RenderPipeline, range: impl Fn(&Shape) -> Range<u32>) {
        if let Some((inside, cockpit)) = self.seated() {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(1, &self.scene_group, &[]);
            pass.set_bind_group(2, &cockpit.skin, &[]);
            cockpit.shape.bind(pass);
            pass.draw_indexed(range(&cockpit.shape), 0, inside.cockpit..inside.cockpit + 1);
        }
    }

    pub(super) fn shape(&self, draw: &Draw) -> &Shape {
        &self.hangar.aircraft[draw.aircraft].levels[draw.level]
    }

    fn draw_glass(&self, pass: &mut wgpu::RenderPass<'_>, draws: &[Draw]) {
        self.draw_shapes(pass, &self.pipelines.lit.tint, draws, |s| s.model.glass.clone());
        self.draw_shapes(pass, &self.pipelines.lit.glint, draws, |s| s.model.glass.clone());
    }

    fn draw_shapes(&self, pass: &mut wgpu::RenderPass<'_>, pipeline: &wgpu::RenderPipeline, draws: &[Draw], range: impl Fn(&Shape) -> Range<u32>) {
        if draws.is_empty() {
            return;
        }
        pass.set_pipeline(pipeline);
        pass.set_bind_group(1, &self.scene_group, &[]);
        for draw in draws {
            let shape = self.shape(draw);
            let Some(skin) = self.hangar.skin(self.hangar.aircraft[draw.aircraft].family, draw.livery) else { continue };
            pass.set_bind_group(2, skin, &[]);
            shape.bind(pass);
            pass.draw_indexed(range(shape), 0, draw.row..draw.row + 1);
        }
    }

    fn draw_flames(&self, pass: &mut wgpu::RenderPass<'_>, draws: &[Draw]) {
        if draws.iter().any(|d| !d.flames.is_empty()) {
            pass.set_bind_group(1, &self.flame_group, &[]);
            for draw in draws {
                for (flame, engulfed) in draw.flames.clone().zip(draw.engulfed) {
                    pass.set_pipeline(if engulfed { &self.pipelines.flame_around } else { &self.pipelines.flame });
                    pass.draw(0..36, flame..flame + 1);
                }
            }
        }
    }
}
