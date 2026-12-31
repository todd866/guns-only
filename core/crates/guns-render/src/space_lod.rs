//! Threaded octree LOD manager for the asteroid rock mesh.
//!
//! Splits space inside `[-2048, +2048]^3` into octree chunks (`16^3` surface-nets cells each) that refine near the camera
//! and ahead of the pod. Chunks are meshed on background worker threads so drawing never stalls. Parent chunks remain drawn
//! until all non-empty children are ready (no popping), and every chunk extrudes a tiny inward skirt on its boundary edges
//! (no cracks between LOD levels).

use crate::Gpu;
use crate::space_mesh::{Mesh, RockField, RockVertex, extract_lod_chunk};
use guns_core::{V3, v3};
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

/// Root half-extent in metres: covers `[-2048, +2048]^3`.
pub const ROOT_HALF: f64 = 2048.0;
/// Cells per chunk along each axis.
pub const CHUNK_CELLS: usize = 16;

/// Identifies one octree node.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NodeKey {
    pub level: u8,
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl NodeKey {
    pub const ROOT: NodeKey = NodeKey { level: 0, x: 0, y: 0, z: 0 };

    pub fn size(self) -> f64 {
        (ROOT_HALF * 2.0) / (1u32 << self.level) as f64
    }

    pub fn step(self) -> f64 {
        self.size() / CHUNK_CELLS as f64
    }

    pub fn min(self) -> V3 {
        let s = self.size();
        v3(-ROOT_HALF + self.x as f64 * s, -ROOT_HALF + self.y as f64 * s, -ROOT_HALF + self.z as f64 * s)
    }

    pub fn center(self) -> V3 {
        let h = self.size() * 0.5;
        self.min() + v3(h, h, h)
    }

    pub fn children(self) -> [NodeKey; 8] {
        let l = self.level + 1;
        let (x, y, z) = (self.x * 2, self.y * 2, self.z * 2);
        [
            NodeKey { level: l, x, y, z },
            NodeKey { level: l, x: x + 1, y, z },
            NodeKey { level: l, x, y: y + 1, z },
            NodeKey { level: l, x: x + 1, y: y + 1, z },
            NodeKey { level: l, x, y, z: z + 1 },
            NodeKey { level: l, x: x + 1, y, z: z + 1 },
            NodeKey { level: l, x, y: y + 1, z: z + 1 },
            NodeKey { level: l, x: x + 1, y: y + 1, z: z + 1 },
        ]
    }
}

/// GPU-side chunk ready to draw.
pub struct ChunkGpu {
    pub vertices: wgpu::Buffer,
    pub indices: wgpu::Buffer,
    pub index_count: u32,
    pub center: V3,
    pub radius: f64,
    bounds: Bounds,
    batches: Vec<Bounds>,
}

enum Entry {
    Empty,
    Ready(ChunkGpu),
}

struct Job {
    key: NodeKey,
    priority: f64,
}

struct WorkerResult {
    key: NodeKey,
    mesh: Mesh<RockVertex>,
    bounds: Bounds,
    batches: Vec<Bounds>,
}

/// Shared priority queue so worker threads always mesh the closest visible chunks first.
struct Queue {
    jobs: Vec<Job>,
    stop: bool,
}

pub struct RockLod {
    rock: Arc<dyn RockField>,
    max_level: u8,
    min_level: u8,
    split_ratio: f64,
    mouth: V3,
    cache: HashMap<NodeKey, Entry>,
    /// Cached `field(center)` outside-surface test so `select_many` never re-evaluates the static rock SDF.
    outside: HashMap<NodeKey, bool>,
    inflight: HashSet<NodeKey>,
    queue: Arc<(Mutex<Queue>, std::sync::Condvar)>,
    rx: Receiver<WorkerResult>,
    _workers: Vec<JoinHandle<()>>,
    /// Chunks selected to draw this frame.
    visible: Vec<NodeKey>,
    visible_sig: u64,
    req_scratch: Vec<(NodeKey, f64)>,
    /// Chunks carved while already in-flight so they get re-meshed immediately after landing.
    pending_dirty: HashSet<NodeKey>,
    /// Incremented whenever a new non-empty chunk is uploaded (used to invalidate static shadow cascades).
    generation: u64,
}

impl RockLod {
    pub fn new(rock: Arc<dyn RockField>, high_detail: bool) -> RockLod {
        let (mouth, _) = rock.mouth();
        let max_level = if high_detail { 6 } else { 5 };
        let min_level = 2; // Level 2 = 1024 m chunks (64 m cells) minimum
        let split_ratio = if high_detail { 2.08 } else { 1.55 };
        let queue = Arc::new((Mutex::new(Queue { jobs: Vec::new(), stop: false }), std::sync::Condvar::new()));
        let (tx, rx) = mpsc::channel();
        // Keep Apple TV (detail == 0) at 2 meshing threads so performance cores stay free for 60 fps render/sim.
        let max_threads = if high_detail { 4 } else { 2 };
        let threads = thread::available_parallelism().map_or(2, |n| n.get().clamp(2, max_threads));
        let mut workers = Vec::with_capacity(threads);
        for _ in 0..threads {
            let q = Arc::clone(&queue);
            let r = Arc::clone(&rock);
            let tx: Sender<WorkerResult> = tx.clone();
            workers.push(thread::spawn(move || worker_loop(q, r, tx)));
        }
        RockLod {
            rock,
            max_level,
            min_level,
            split_ratio,
            mouth,
            cache: HashMap::new(),
            outside: HashMap::new(),
            inflight: HashSet::new(),
            queue,
            rx,
            _workers: workers,
            visible: Vec::new(),
            visible_sig: 0,
            req_scratch: Vec::new(),
            pending_dirty: HashSet::new(),
            generation: 0,
        }
    }

    /// Signature combining uploaded chunk generation and currently selected visible chunk keys.
    pub fn generation(&self) -> u64 {
        self.generation ^ self.visible_sig
    }

    /// Non-blocking per-frame update: uploads finished chunks from background threads (bounded by both count and time),
    /// requests finer chunks near `eyes`, and selects the exact crack-free set of chunks to draw this frame.
    pub fn update(&mut self, gpu: &Gpu, eye: V3, upload_budget: usize) -> usize {
        self.update_many(gpu, &[eye], upload_budget, 1.2)
    }

    pub fn update_many(&mut self, gpu: &Gpu, eyes: &[V3], upload_budget: usize, max_ms: f32) -> usize {
        let uploaded = self.drain(gpu, upload_budget, max_ms);

        let mut wanted = std::mem::take(&mut self.visible);
        wanted.clear();
        let mut to_request = std::mem::take(&mut self.req_scratch);
        to_request.clear();
        self.select_many(NodeKey::ROOT, eyes, &mut wanted, &mut to_request);
        let mut sig = 0u64;
        for k in &wanted {
            let h = ((k.level as u64) << 48)
                ^ ((k.x as u32 as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15))
                ^ ((k.y as u32 as u64).wrapping_mul(0xc2b2_ae3d_27d4_eb4f))
                ^ ((k.z as u32 as u64).wrapping_mul(0x1656_67b1_9e37_79f9));
            sig = sig.rotate_left(7) ^ h;
        }
        self.visible_sig = sig;
        self.visible = wanted;

        if !to_request.is_empty() {
            let (lock, cv) = &*self.queue;
            let mut q = lock.lock().unwrap();
            let mut added = false;
            for (key, prio) in to_request.drain(..) {
                if self.inflight.insert(key) {
                    q.jobs.push(Job { key, priority: prio });
                    added = true;
                }
            }
            if added {
                // Keep closest chunks at the end so `pop()` picks highest priority first.
                q.jobs.sort_by(|a, b| b.priority.partial_cmp(&a.priority).unwrap_or(std::cmp::Ordering::Equal));
                cv.notify_all();
            }
        }
        self.req_scratch = to_request;
        uploaded
    }

    pub fn visible_count(&self) -> usize {
        self.visible.len()
    }

    /// Re-mesh all cached/outside octree chunks overlapping `boxes` without hiding old geometry until new meshes arrive.
    pub fn invalidate_boxes(&mut self, boxes: &[(V3, V3)]) {
        if boxes.is_empty() {
            return;
        }
        let overlaps = |key: NodeKey| -> bool {
            let mn = key.min();
            let sz = key.size();
            let pad = key.step() * 2.0;
            let kmin = v3(mn.x - pad, mn.y - pad, mn.z - pad);
            let kmax = v3(mn.x + sz + pad, mn.y + sz + pad, mn.z + sz + pad);
            boxes.iter().any(|&(bmin, bmax)| {
                kmin.x <= bmax.x && kmax.x >= bmin.x
                    && kmin.y <= bmax.y && kmax.y >= bmin.y
                    && kmin.z <= bmax.z && kmax.z >= bmin.z
            })
        };
        self.outside.retain(|&key, _| !overlaps(key));
        // A cut can arrive before a chunk's first upload. Coalesce those edits into one follow-up job.
        self.pending_dirty.extend(self.inflight.iter().copied().filter(|&key| overlaps(key)));
        let mut to_queue = Vec::new();
        for &key in self.cache.keys() {
            if key.level >= self.min_level && overlaps(key) {
                to_queue.push(key);
            }
        }
        if to_queue.is_empty() {
            return;
        }
        let (lock, cv) = &*self.queue;
        let mut q = lock.lock().unwrap();
        let mut added = false;
        for key in to_queue {
            if self.inflight.insert(key) {
                q.jobs.push(Job { key, priority: -1.0 });
                added = true;
            } else {
                self.pending_dirty.insert(key);
            }
        }
        if added {
            q.jobs.sort_by(|a, b| b.priority.partial_cmp(&a.priority).unwrap_or(std::cmp::Ordering::Equal));
            cv.notify_all();
        }
    }

    /// Wait until all chunks needed for `eye` (up to `max_level`) are finished and uploaded.
    /// Used only by offline screenshot tools so real-time drawing never blocks.
    pub fn settle(&mut self, gpu: &Gpu, eye: V3) {
        self.settle_many(gpu, &[eye]);
    }

    pub fn settle_many(&mut self, gpu: &Gpu, eyes: &[V3]) {
        loop {
            self.update_many(gpu, eyes, 128, 1_000.0);
            if self.inflight.is_empty() {
                break;
            }
            if let Ok(res) = self.rx.recv() {
                self.accept(gpu, res);
            }
        }
    }

    /// Iterate over visible GPU chunks, frustum-culled by `view_proj` (zero heap allocations).
    pub fn chunks<'a>(&'a self, eye: V3, view_proj: &'a guns_models::affine::Mat4) -> impl Iterator<Item = &'a ChunkGpu> + 'a {
        let planes = Planes::new(view_proj);
        self.visible.iter().filter_map(move |key| match self.cache.get(key) {
            Some(Entry::Ready(chunk)) if planes.sees(eye, &chunk.bounds) => Some(chunk),
            _ => None,
        })
    }

    /// All currently loaded visible chunks (including behind camera, for shadow pass; zero heap allocations).
    pub fn all_visible(&self) -> impl Iterator<Item = &ChunkGpu> + '_ {
        self.visible.iter().filter_map(|k| match self.cache.get(k) {
            Some(Entry::Ready(c)) => Some(c),
            _ => None,
        })
    }

    fn drain(&mut self, gpu: &Gpu, budget: usize, max_ms: f32) -> usize {
        let start = std::time::Instant::now();
        let mut done = 0;
        while done < budget {
            if done > 0 && start.elapsed().as_secs_f32() * 1e3 >= max_ms {
                break;
            }
            match self.rx.try_recv() {
                Ok(res) => {
                    self.accept(gpu, res);
                    done += 1;
                }
                Err(_) => break,
            }
        }
        done
    }

    fn accept(&mut self, gpu: &Gpu, res: WorkerResult) {
        self.inflight.remove(&res.key);
        if res.mesh.indices.is_empty() {
            if matches!(self.cache.insert(res.key, Entry::Empty), Some(Entry::Ready(_))) {
                self.generation = self.generation.wrapping_add(1);
            }
        } else {
            let vertices = upload_buf(gpu, "rock chunk v", wgpu::BufferUsages::VERTEX, bytemuck::cast_slice(&res.mesh.vertices));
            let indices = upload_buf(gpu, "rock chunk i", wgpu::BufferUsages::INDEX, bytemuck::cast_slice(&res.mesh.indices));
            let half = res.key.size() * 0.5;
            self.cache.insert(
                res.key,
                Entry::Ready(ChunkGpu {
                    vertices,
                    indices,
                    index_count: res.mesh.indices.len() as u32,
                    center: res.key.center(),
                    radius: half * 1.85,
                    bounds: res.bounds,
                    batches: res.batches,
                }),
            );
            self.generation = self.generation.wrapping_add(1);
        }
        if self.pending_dirty.remove(&res.key) {
            let (lock, cv) = &*self.queue;
            let mut q = lock.lock().unwrap();
            if self.inflight.insert(res.key) {
                q.jobs.push(Job { key: res.key, priority: -1.0 });
                cv.notify_all();
            }
        }
    }

    fn nearest_eye(eyes: &[V3], p: V3) -> f64 {
        eyes.iter().map(|e| (p - *e).length()).fold(f64::MAX, f64::min)
    }

    fn is_outside(&mut self, key: NodeKey) -> bool {
        if key.level < 1 {
            return false;
        }
        if let Some(&out) = self.outside.get(&key) {
            return out;
        }
        let half = key.size() * 0.5;
        let d = self.rock.field(key.center(), (half * 0.25).min(64.0));
        // Conservative bound: half-diagonal is sqrt(3)*half = 1.732*half, plus margin for rock relief/lip.
        let out = d.abs() > half * 1.85 + 90.0;
        self.outside.insert(key, out);
        out
    }

    fn wants_split_many(&self, key: NodeKey, eyes: &[V3]) -> bool {
        if key.level < self.min_level {
            return true;
        }
        let split = eyes.len() > 1;
        let size = key.size();
        let center = key.center();
        let dist = Self::nearest_eye(eyes, center);
        let max_lvl = if split && dist > 180.0 {
            self.max_level.saturating_sub(1)
        } else {
            self.max_level
        };
        if key.level >= max_lvl {
            return false;
        }
        // Always keep the tunnel mouth and bore well-resolved so the opening reads crisply even from 500 m away.
        let tv = self.max_level <= 5;
        let mouth_lvl = if split && tv { 2 } else if split { 3 } else { 4 };
        if key.level < mouth_lvl && (center - self.mouth).length() < size * 1.1 + 140.0 {
            return true;
        }
        let eff_ratio = if split && tv { self.split_ratio * 0.50 } else if split { self.split_ratio * 0.62 } else { self.split_ratio };
        dist < size * eff_ratio
    }

    fn select_many(&mut self, key: NodeKey, eyes: &[V3], out: &mut Vec<NodeKey>, req: &mut Vec<(NodeKey, f64)>) {
        if self.is_outside(key) {
            return;
        }

        if let Some(Entry::Empty) = self.cache.get(&key) {
            return;
        }

        let want_split = self.wants_split_many(key, eyes);
        if want_split {
            let kids = key.children();
            // Check whether every non-culled child is already cached.
            let mut all_ready = true;
            for kid in kids {
                if self.is_outside(kid) {
                    continue;
                }
                if !self.cache.contains_key(&kid) {
                    all_ready = false;
                    if kid.level >= self.min_level {
                        req.push((kid, Self::nearest_eye(eyes, kid.center()) + f64::from(kid.level) * 40.0));
                    }
                }
            }
            if all_ready || key.level < self.min_level {
                for kid in kids {
                    self.select_many(kid, eyes, out, req);
                }
                return;
            }
        }

        if self.cache.contains_key(&key) {
            out.push(key);
        } else if key.level >= self.min_level {
            req.push((key, Self::nearest_eye(eyes, key.center())));
        }
    }
}

impl Drop for RockLod {
    fn drop(&mut self) {
        let (lock, cv) = &*self.queue;
        {
            let mut q = lock.lock().unwrap();
            q.stop = true;
            q.jobs.clear();
        }
        cv.notify_all();
    }
}

fn worker_loop(queue: Arc<(Mutex<Queue>, std::sync::Condvar)>, rock: Arc<dyn RockField>, tx: Sender<WorkerResult>) {
    loop {
        let job = {
            let (lock, cv) = &*queue;
            let mut q = lock.lock().unwrap();
            while q.jobs.is_empty() && !q.stop {
                q = cv.wait(q).unwrap();
            }
            if q.stop {
                return;
            }
            q.jobs.pop()
        };
        if let Some(job) = job {
            let mut mesh = extract_lod_chunk(rock.as_ref(), job.key.min(), job.key.step(), CHUNK_CELLS);
            // Include the skirt and any freshly excavated surface. Do this off the render thread.
            let bounds = Bounds::of(mesh.vertices.iter().map(|v| v.pos));
            let batches = rock_batches(&mut mesh, job.key);
            if tx.send(WorkerResult { key: job.key, mesh, bounds, batches }).is_err() {
                return;
            }
        }
    }
}

fn upload_buf(gpu: &Gpu, label: &str, usage: wgpu::BufferUsages, bytes: &[u8]) -> wgpu::Buffer {
    let size = (bytes.len() as u64).max(4);
    let buf = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage: usage | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    if !bytes.is_empty() {
        gpu.queue.write_buffer(&buf, 0, bytes);
    }
    buf
}

const ROCK_INDICES: usize = 3 * 32;

// Sort opaque faces once on the mesh worker. A small spatial bin keeps nearby
// triangles together. The actual bounds include all three corners, even across bins.
fn rock_batches(mesh: &mut Mesh<RockVertex>, key: NodeKey) -> Vec<Bounds> {
    if mesh.indices.len() <= ROCK_INDICES { return Vec::new(); }
    let min = key.min();
    let step = (4.0 / key.size()) as f32;
    let cell = |p: f32, base: f64| (((p-base as f32)*step) as usize).min(3);
    let bucket = |i: u32| {
        let [x,y,z] = mesh.vertices[i as usize].pos;
        let (a,b,c) = (cell(x,min.x),cell(y,min.y),cell(z,min.z));
        let spread = |n: usize| (n & 1) | ((n & 2) << 2);
        spread(a) | (spread(b) << 1) | (spread(c) << 2)
    };
    let mut offsets = [0usize; 64];
    for t in mesh.indices.as_chunks::<3>().0 { offsets[bucket(t[0])] += 3; }
    let mut sum = 0;
    for n in &mut offsets {
        let size = *n;
        *n = sum;
        sum += size;
    }
    let mut sorted = vec![0; mesh.indices.len()];
    for t in mesh.indices.as_chunks::<3>().0 {
        let at = &mut offsets[bucket(t[0])];
        sorted[*at..*at+3].copy_from_slice(t);
        *at += 3;
    }
    mesh.indices = sorted;
    mesh.indices.chunks(ROCK_INDICES).map(|batch| {
        Bounds::of(batch.iter().map(|&i| mesh.vertices[i as usize].pos))
    }).collect()
}

impl ChunkGpu {
    pub(crate) fn draw_ranges(&self, planes: &Planes, eye: V3, emit: impl FnMut(std::ops::Range<u32>)) {
        planes.ranges(eye, &self.batches, ROCK_INDICES, self.index_count, emit);
    }
}

/// Tight bounds on the generated geometry. A thin part of a wall can occupy
/// just a corner of its octree node, particularly around the tunnel mouth.
pub(crate) struct Bounds {
    middle: V3,
    half: V3,
}

impl Bounds {
    pub(crate) fn of(mut points: impl Iterator<Item = [f32; 3]>) -> Self {
        let mut low = points.next().unwrap_or_default();
        let mut high = low;
        for p in points {
            for i in 0..3 {
                low[i] = low[i].min(p[i]);
                high[i] = high[i].max(p[i]);
            }
        }
        let metres = |[x,y,z]: [f32; 3]| v3(f64::from(x), f64::from(y), f64::from(z));
        let (a,b) = (metres(low), metres(high));
        // Pad for the shader's single-precision subtraction of the eye position.
        Self { middle: (a+b)*0.5, half: (b-a)*0.5 + v3(0.01,0.01,0.01) }
    }
}

/// The four side planes of the eye-relative reversed infinite projection.
/// No far cut, and no near cut for geometry crossing the viewer.
pub(crate) struct Planes([(V3, V3); 4]);

impl Planes {
    pub(crate) fn new(m: &guns_models::affine::Mat4) -> Self {
        let row = |i: usize| v3(f64::from(m[0][i]), f64::from(m[1][i]), f64::from(m[2][i]));
        let (x,y,w) = (row(0),row(1),row(3));
        Self([w+x,w-x,w+y,w-y].map(|n| (n, v3(n.x.abs(),n.y.abs(),n.z.abs()))))
    }

    pub(crate) fn ranges(&self, eye: V3, batches: &[Bounds], size: usize, count: u32,
                         mut emit: impl FnMut(std::ops::Range<u32>)) {
        let mut start = 0;
        for (j, bounds) in batches.iter().enumerate() {
            if self.sees(eye, bounds) { continue; }
            let end = (j * size) as u32;
            if start < end { emit(start..end); }
            start = end + size as u32;
        }
        if start < count { emit(start..count); }
    }

    pub(crate) fn sees(&self, eye: V3, bounds: &Bounds) -> bool {
        let rel = bounds.middle - eye;
        self.0.iter().all(|&(n, extent)| n.dot(rel) + extent.dot(bounds.half) >= 0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_pane_keeps_crossing_faces_and_rejects_rock_behind_its_own_camera() {
        let eye = v3(500., 120., -36.);
        for aspect in [0.55, 0.89, 1.78] {
            for heading in [0.0, 1.1, std::f64::consts::PI + 0.1] {
                let att = guns_core::Quat::from_heading_pitch_bank(heading, -0.23, 0.72);
                let camera = crate::Camera { eye, att, fov_y: 1.2, near: 0.05 };
                let planes = Planes::new(&camera.view_proj(aspect));
                let point = |x,y,z| {
                    let p = eye + att.rotate(v3(x,y,z));
                    [p.x as f32, p.y as f32, p.z as f32]
                };
                let sees = |a,b| planes.sees(eye, &Bounds::of([a,b].into_iter()));
                assert!(!sees(point(0.,0.,-50.), point(1.,1.,-49.)));
                assert!(!sees(point(50.,0.,10.), point(51.,1.,10.)));
                assert!(sees(point(-50.,0.,10.), point(50.,0.,10.)));
                assert!(sees(point(0.,0.,-1.), point(0.,0.,1.)));
                let edge = 100.0 * (camera.fov_y * 0.5).tan();
                for sign in [-1., 1.] {
                    let corner = point(sign * edge * aspect, sign * edge, 100.);
                    assert!(sees(corner, corner));
                }
            }
        }
    }

    #[test]
    fn batch_sort_preserves_triangle_winding_and_ranges_keep_a_partial_tail() {
        let mut mesh = Mesh::default();
        for z in [100., -100.] {
            for x in [0., 1., 2.] {
                mesh.vertices.push(RockVertex { pos: [x,0.,z], mat: [0.;4], normal: [0.;3], seam: 0. });
            }
        }
        for _ in 0..ROCK_INDICES / 3 { mesh.indices.extend([0,1,2,3,5,4]); }
        mesh.indices.extend([0,1,2]);
        let batches = rock_batches(&mut mesh, NodeKey::ROOT);
        let camera = crate::Camera { eye: V3::ZERO, att: guns_core::Quat::from_heading_pitch_bank(0.,0.,0.),
            fov_y: 1.2, near: 0.05 };
        let planes = Planes::new(&camera.view_proj(1.));
        let mut ranges = Vec::new();
        let count = mesh.indices.len() as u32;
        planes.ranges(camera.eye, &batches, ROCK_INDICES, count, |r| ranges.push(r));
        assert_eq!(ranges, vec![ROCK_INDICES as u32..count]);
        assert!(mesh.indices[..ROCK_INDICES].as_chunks::<3>().0.iter().all(|&t| t == [3,5,4]));
        assert!(mesh.indices[ROCK_INDICES..].as_chunks::<3>().0.iter().all(|&t| t == [0,1,2]));
    }

    struct Empty;
    impl RockField for Empty {
        fn seed(&self) -> u64 { 1 }
        fn field(&self, _: V3, _: f64) -> f64 { 1.0 }
        fn out(&self, _: V3) -> V3 { v3(0., 1., 0.) }
        fn mouth(&self) -> (V3, V3) { (V3::ZERO, self.out(V3::ZERO)) }
        fn cavern(&self) -> (V3, f64) { (V3::ZERO, 1.) }
        fn tunnel(&self, _: V3) -> Option<(f64, f64, V3)> { None }
        fn bowl(&self, _: V3) -> f32 { 0. }
        fn lamps(&self) -> Vec<(V3, V3)> { vec![] }
    }

    #[test]
    fn cuts_during_first_mesh_only_requeue_the_affected_chunk_once() {
        let mut lod = RockLod::new(Arc::new(Empty), false);
        let near = NodeKey { level: 5, x: 16, y: 16, z: 16 };
        let far = NodeKey { x: 20, ..near };
        lod.inflight.extend([near, far]);
        for _ in 0..3 {
            lod.invalidate_boxes(&[(near.center(), near.center())]);
        }
        assert_eq!(lod.pending_dirty, HashSet::from([near]));
        assert!(lod.queue.0.lock().unwrap().jobs.is_empty());
    }
}
