//! Lists of numbers rebuilt every frame and read by shaders.

use crate::gpu::Gpu;

/// A list with room for a fixed number of entries on the graphics card. What does not fit is left
/// out, so callers add the most important things first.
pub struct Table<T> {
    rows: Vec<T>,
    room: usize,
    pub buffer: wgpu::Buffer,
}

impl<T: bytemuck::Pod> Table<T> {
    pub fn new(gpu: &Gpu, label: &str, room: usize) -> Table<T> {
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: (room * size_of::<T>()) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Table { rows: Vec::with_capacity(room), room, buffer }
    }

    pub fn clear(&mut self) {
        self.rows.clear();
    }

    pub fn len(&self) -> u32 {
        self.rows.len() as u32
    }

    /// Add rows together or not at all. Returns the number of the first.
    pub fn add(&mut self, rows: impl ExactSizeIterator<Item = T>) -> Option<u32> {
        let first = self.rows.len();
        (first + rows.len() <= self.room).then(|| {
            self.rows.extend(rows);
            first as u32
        })
    }

    pub fn send(&self, gpu: &Gpu) {
        if !self.rows.is_empty() {
            gpu.queue.write_buffer(&self.buffer, 0, bytemuck::cast_slice(&self.rows));
        }
    }
}
