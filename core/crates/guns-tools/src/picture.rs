//! Pictures in memory: cutting, enlarging and laying side by side.

use crate::offscreen::save_png;

/// Tightly packed RGBA, top row first.
#[derive(Clone)]
pub struct Picture {
    pub size: (u32, u32),
    pub rgba: Vec<u8>,
}

impl Picture {
    pub fn blank(size: (u32, u32)) -> Picture {
        Picture { size, rgba: [24, 24, 26, 255].repeat((size.0 * size.1) as usize) }
    }

    pub fn save(&self, path: &str) {
        save_png(path, self.size, &self.rgba);
    }

    fn texel(&self, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * self.size.0 + x) * 4) as usize;
        [self.rgba[i], self.rgba[i + 1], self.rgba[i + 2], self.rgba[i + 3]]
    }

    /// `size` pixels centred on `at`, each shown as a square of `times` by `times`.
    pub fn close_up(&self, at: (f64, f64), size: (u32, u32), times: u32) -> Picture {
        let start = |c: f64, n: u32, all: u32| (c.round() as i64 - n as i64 / 2).clamp(0, all as i64 - n as i64) as u32;
        let (x0, y0) = (start(at.0, size.0, self.size.0), start(at.1, size.1, self.size.1));
        let mut out = Picture::blank((size.0 * times, size.1 * times));
        for y in 0..out.size.1 {
            for x in 0..out.size.0 {
                let i = ((y * out.size.0 + x) * 4) as usize;
                out.rgba[i..i + 4].copy_from_slice(&self.texel(x0 + x / times, y0 + y / times));
            }
        }
        out
    }

    pub fn paste(&mut self, from: &Picture, corner: (u32, u32)) {
        for y in 0..from.size.1.min(self.size.1.saturating_sub(corner.1)) {
            let n = from.size.0.min(self.size.0.saturating_sub(corner.0)) as usize * 4;
            let (a, b) = ((y * from.size.0 * 4) as usize, (((y + corner.1) * self.size.0 + corner.0) * 4) as usize);
            self.rgba[b..b + n].copy_from_slice(&from.rgba[a..a + n]);
        }
    }

    /// Equal pictures in rows of `across`, with a thin gap between.
    pub fn grid(pictures: &[Picture], across: u32) -> Picture {
        const GAP: u32 = 4;
        let (w, h) = pictures[0].size;
        let down = (pictures.len() as u32).div_ceil(across);
        let mut out = Picture::blank((across * (w + GAP) - GAP, down * (h + GAP) - GAP));
        for (i, p) in pictures.iter().enumerate() {
            let i = i as u32;
            out.paste(p, ((i % across) * (w + GAP), (i / across) * (h + GAP)));
        }
        out
    }
}
