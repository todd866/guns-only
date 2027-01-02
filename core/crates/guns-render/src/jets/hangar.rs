//! The aircraft that have been loaded: triangles, textures and working parts.

use crate::bindings::{group, picture, sampler};
use crate::gpu::Gpu;
use crate::models::textures::{Picture, shrink_color, shrink_detail, sizes};
use crate::upload;
use crate::models::{cloth, flat, packed, signer};
use crate::models::{Look, Model, ModelError, Place};
use crate::jets::pose::Rig;
use guns_core::{JetKind, Livery, V3};
use wgpu::util::DeviceExt;

/// The files of one family of aircraft that share their textures.
pub struct AircraftFiles<'a> {
    /// For each kind, three models from the most detailed to the least.
    pub kinds: &'a [(JetKind, [&'a [u8]; 3])],
    /// The textures, all as PNG files, all packed by `guns bake`, or all made by `flat::flatten`.
    pub detail: &'a [u8],
    pub colors: &'a [(Livery, &'a [u8])],
}

pub struct Aircraft {
    pub kind: JetKind,
    pub levels: Vec<Shape>,
    pub family: usize,
    /// Metres squared covered seen from the side, from above and from ahead.
    pub outline: V3,
    /// The middle and the radius of a ball that holds all of it, in body axes.
    pub middle: V3,
    pub radius: f64,
}

/// One model on the graphics card.
pub struct Shape {
    pub model: Model,
    pub rig: Rig,
    places: wgpu::Buffer,
    looks: wgpu::Buffer,
    indices: wgpu::Buffer,
}

impl Shape {
    pub fn load(gpu: &Gpu, label: &str, file: &[u8]) -> Result<Shape, ModelError> {
        Ok(Shape::of(gpu, label, Model::read(file)?))
    }

    fn of(gpu: &Gpu, label: &str, mut model: Model) -> Shape {
        let buffer = |contents: &[u8], usage| gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents, usage });
        let places = buffer(bytemuck::cast_slice(&model.places), wgpu::BufferUsages::VERTEX);
        let looks = buffer(bytemuck::cast_slice(&model.looks), wgpu::BufferUsages::VERTEX);
        let indices = buffer(bytemuck::cast_slice(&model.indices), wgpu::BufferUsages::INDEX);
        // The graphics card has them now.
        (model.places, model.looks, model.indices) = Default::default();
        Shape { rig: Rig::new(&model), model, places, looks, indices }
    }

    pub fn bind(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_vertex_buffer(0, self.places.slice(..));
        pass.set_vertex_buffer(1, self.looks.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
    }
}

pub const PLACE: wgpu::VertexBufferLayout<'_> = wgpu::VertexBufferLayout {
    array_stride: size_of::<Place>() as u64,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Uint8x4],
};
pub const LOOK: wgpu::VertexBufferLayout<'_> = wgpu::VertexBufferLayout {
    array_stride: size_of::<Look>() as u64,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![2 => Snorm16x4, 3 => Snorm8x4, 4 => Unorm16x2, 5 => Snorm8x4, 6 => Snorm8x4],
};

impl Aircraft {
    fn load(gpu: &Gpu, kind: JetKind, files: &[&[u8]; 3], family: usize) -> Result<Aircraft, ModelError> {
        Ok(Aircraft::of(kind, files.iter().map(|f| Shape::load(gpu, "aircraft", f)).collect::<Result<Vec<_>, _>>()?, family))
    }

    fn of(kind: JetKind, levels: Vec<Shape>, family: usize) -> Aircraft {
        let reach = &levels[0].model.reach;
        let along = |axis: V3| reach.iter().map(|p| p.dot(axis)).fold((f64::MAX, f64::MIN), |(lo, hi), d| (lo.min(d), hi.max(d)));
        let (x, y, z) = (along(V3::RIGHT), along(V3::UP), along(V3::FORWARD));
        let (wide, high, long) = (x.1 - x.0, y.1 - y.0, z.1 - z.0);
        let middle = V3 { x: (x.0 + x.1) * 0.5, y: (y.0 + y.1) * 0.5, z: (z.0 + z.1) * 0.5 };
        let radius = reach.iter().map(|p| (*p - middle).length()).fold(0.0, f64::max);
        // A fighter fills about this much of the box around it from each side.
        let outline = V3 { x: high * long * 0.45, y: wide * long * 0.43, z: wide * high * 0.20 };
        Aircraft { kind, levels, family, outline, middle, radius }
    }
}

/// Everything loaded so far.
#[derive(Default)]
pub struct Hangar {
    pub aircraft: Vec<Aircraft>,
    /// For each family, its paint schemes.
    skins: Vec<Vec<(Livery, wgpu::BindGroup)>>,
}

impl Hangar {
    pub fn load(&mut self, gpu: &Gpu, layout: &wgpu::BindGroupLayout, sheen: &wgpu::Sampler, files: &AircraftFiles<'_>) -> Result<(), ModelError> {
        let family = self.skins.len();
        let aircraft = files.kinds.iter().map(|(kind, models)| Aircraft::load(gpu, *kind, models, family)).collect::<Result<Vec<_>, _>>()?;
        // Only the player's jet is ever seen close enough for the largest pictures on the small machine.
        let own = files.kinds.iter().any(|(kind, _)| matches!(kind, JetKind::F15EX | JetKind::Gunship | JetKind::Heron | JetKind::Swift | JetKind::Cub | JetKind::Signer));
        let skip = usize::from(gpu.quality.detail == 0 && !own);
        let texture = Texture::new(gpu, files.detail, skip)?;
        let skins = files.colors.iter().map(|(livery, file)| Ok((*livery, texture.skin(gpu, layout, sheen, file, false)?))).collect::<Result<Vec<_>, ModelError>>()?;
        // A better model of a jet that is here already takes its place, and its old paint goes.
        self.aircraft.retain(|old| {
            let replaced = aircraft.iter().any(|new| new.kind == old.kind);
            if replaced {
                self.skins[old.family].clear();
            }
            !replaced
        });
        self.aircraft.extend(aircraft);
        self.skins.push(skins);
        Ok(())
    }

    /// Somebody who talks with his hands. He is made here, and there is nothing to fetch.
    pub fn make_signer(&mut self, gpu: &Gpu, layout: &wgpu::BindGroupLayout, sheen: &wgpu::Sampler) -> Result<(), ModelError> {
        if self.find(JetKind::Signer).is_some() {
            return Ok(());
        }
        let level = |fine| signer::model(fine).map(|m| Shape::of(gpu, "signer", m));
        // Half of it on a television, until one has been timed with him filling the picture.
        let levels = vec![level(if gpu.quality.detail == 0 { 0.5 } else { 1.0 })?, level(0.4)?, level(0.25)?];
        let [color, detail] = cloth::pictures()?;
        let skin = Texture::new(gpu, &detail, 0)?.skin(gpu, layout, sheen, &color, false)?;
        self.aircraft.push(Aircraft::of(JetKind::Signer, levels, self.skins.len()));
        self.skins.push(vec![(Livery::School, skin)]);
        Ok(())
    }

    pub fn find(&self, kind: JetKind) -> Option<usize> {
        self.aircraft.iter().position(|a| a.kind == kind)
    }

    /// The paint for a jet, or the family's first when it has none by that name.
    pub fn skin(&self, family: usize, livery: Livery) -> Option<&wgpu::BindGroup> {
        let skins = &self.skins[family];
        skins.iter().find(|(l, _)| *l == livery).or(skins.first()).map(|(_, g)| g)
    }
}

/// A detail picture that any number of colour pictures can share.
pub struct Texture {
    /// Every size of it, which PNG colour pictures need when they are shrunk. Packed ones do not.
    levels: Vec<Picture>,
    view: wgpu::TextureView,
    skip: usize,
}

impl Texture {
    /// `skip` leaves out that many of the largest levels. The file may be a PNG, packed or flat.
    pub fn new(gpu: &Gpu, detail: &[u8], skip: usize) -> Result<Texture, ModelError> {
        if packed::is_packed(detail) {
            return Ok(Texture { levels: Vec::new(), view: upload::packed(gpu, "skin detail", detail, false, skip)?, skip });
        }
        if flat::is_flat(detail) {
            return Ok(Texture { levels: Vec::new(), view: upload::flat(gpu, "skin detail", detail, wgpu::TextureFormat::Rgba8Unorm, skip)?, skip });
        }
        let levels = shrink_detail(Picture::read(detail)?);
        let view = upload::picture(gpu, "skin detail", &sizes(&levels, skip), wgpu::TextureFormat::Rgba8Unorm);
        Ok(Texture { levels, view, skip })
    }

    pub fn skin(&self, gpu: &Gpu, layout: &wgpu::BindGroupLayout, sheen: &wgpu::Sampler, color: &[u8], trainer: bool) -> Result<wgpu::BindGroup, ModelError> {
        let color = if packed::is_packed(color) {
            upload::packed(gpu, "skin colour", color, true, self.skip)?
        } else if flat::is_flat(color) {
            upload::flat(gpu, "skin colour", color, wgpu::TextureFormat::Rgba8UnormSrgb, self.skip)?
        } else {
            let color = shrink_color(Picture::read(color)?, &self.levels)?;
            upload::picture(gpu, "skin colour", &sizes(&color, self.skip), wgpu::TextureFormat::Rgba8UnormSrgb)
        };
        if trainer { super::placard::stamp(gpu,&color,&self.view)?; }
        Ok(group(gpu, "skin", layout, &[picture(&color), picture(&self.view), sampler(sheen)]))
    }
}
