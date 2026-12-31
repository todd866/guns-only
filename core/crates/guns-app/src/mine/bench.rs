//! Per-frame timing recorder for the space mine benchmark (`--space` on Apple TV / Mac).
//!
//! Records every rendered frame's wall-clock gap, CPU phases (`think`, `draw`, `wait`, `lod`, `dyn`, `encode`, `furnish`),
//! LOD chunk uploads, triangles, draw calls, shadow calls, and passes, tagged with the current waypoint zone along the
//! autonomous `--space` path. Logs every hitch (`gap > 20 ms`), logs 1-second zone rollups, and writes a complete summary
//! + per-frame CSV to `std::env::temp_dir()` at 30 s checkpoints and upon completing the loop.

use crate::timing::{Cost as FrameCost, Second};
use guns_render::space::{Cost as RenderCost, FrameTiming};
use std::io::Write;
use std::path::PathBuf;

/// Threshold above which an individual frame is logged immediately as a hitch (milliseconds).
const HITCH_MS: f32 = 20.0;
/// Seconds between periodic summary/file flushes so a shortened Apple TV capture still leaves complete files.
const FLUSH_EVERY_S: f64 = 30.0;

#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub frame: u32,
    pub sim_time: f64,
    pub zone: &'static str,
    pub gap_ms: f32,
    pub think_ms: f32,
    pub draw_ms: f32,
    pub wait_ms: f32,
    pub lod_ms: f32,
    pub dyn_ms: f32,
    pub encode_ms: f32,
    pub furnish_ms: f32,
    pub uploads: u32,
    pub triangles: u32,
    pub calls: u32,
    pub shadow_calls: u32,
    pub passes: u32,
}

#[derive(Debug, Default)]
pub struct SpaceBench {
    samples: Vec<Sample>,
    sec_uploads: u32,
    next_flush_s: f64,
    elapsed_wall_s: f64,
    done_logged: bool,
    scene: (u32, u32),
    last_render_cost: RenderCost,
    last_render_timing: FrameTiming,
}

impl SpaceBench {
    pub fn new() -> SpaceBench {
        SpaceBench {
            samples: Vec::with_capacity(12_000),
            sec_uploads: 0,
            next_flush_s: FLUSH_EVERY_S,
            elapsed_wall_s: 0.0,
            done_logged: false,
            scene: (0, 0),
            last_render_cost: RenderCost::default(),
            last_render_timing: FrameTiming::default(),
        }
    }

    /// Capture the render-side cost and micro-timings produced by `space_draw` for the current frame.
    pub fn note_draw(&mut self, cost: RenderCost, timing: FrameTiming, scene: (u32, u32)) {
        self.last_render_cost = cost;
        self.last_render_timing = timing;
        self.scene = scene;
    }

    /// Record one completed frame from `App::count`.
    pub fn record(
        &mut self,
        gap_s: f64,
        cost: FrameCost,
        second_rolled: Option<Second>,
        sim_time: f64,
        zone: &'static str,
        finished: bool,
    ) {
        let frame = self.samples.len() as u32 + 1;
        let gap_ms = (gap_s * 1e3) as f32;
        if gap_s > 0.0 && gap_s < 1.0 {
            self.elapsed_wall_s += gap_s;
        }
        let rt = self.last_render_timing;
        let rc = self.last_render_cost;
        self.sec_uploads += rt.uploads;

        let sample = Sample {
            frame,
            sim_time,
            zone,
            gap_ms,
            think_ms: cost.think,
            draw_ms: cost.draw,
            wait_ms: cost.wait,
            lod_ms: rt.lod_ms,
            dyn_ms: rt.dyn_ms,
            encode_ms: rt.encode_ms,
            furnish_ms: rt.furnish_ms,
            uploads: rt.uploads,
            triangles: rc.triangles,
            calls: rc.calls,
            shadow_calls: rt.shadow_calls,
            passes: rc.passes,
        };
        // Ignore the first two warmup frames when reporting mid-play hitches, but still record them in the CSV.
        if frame > 2 && gap_ms > HITCH_MS {
            log::info!(
                "[space-hitch] f={} t={:.1}s zone={} gap={:.1}ms think={:.2} draw={:.2} wait={:.2} lod={:.2} dyn={:.2} enc={:.2} furn={:.2} up={} tri={} calls={} sh={} pass={}",
                sample.frame,
                sample.sim_time,
                sample.zone,
                sample.gap_ms,
                sample.think_ms,
                sample.draw_ms,
                sample.wait_ms,
                sample.lod_ms,
                sample.dyn_ms,
                sample.encode_ms,
                sample.furnish_ms,
                sample.uploads,
                sample.triangles,
                sample.calls,
                sample.shadow_calls,
                sample.passes,
            );
        }
        self.samples.push(sample);

        if let Some(sec) = second_rolled {
            log::info!(
                "[space-sec] t={:.1}s zone={} fps={:.1} worst_gap={:.1}ms think={:.2} draw={:.2} wait={:.2} tri={} calls={} sh={} pass={} up={} scene={}x{}",
                sim_time,
                zone,
                sec.pictures_per_second,
                sec.worst_gap,
                sec.cost.think,
                sec.cost.draw,
                sec.cost.wait,
                rc.triangles,
                rc.calls,
                rt.shadow_calls,
                rc.passes,
                self.sec_uploads,
                self.scene.0,
                self.scene.1,
            );
            self.sec_uploads = 0;
        }

        if finished && !self.done_logged {
            self.done_logged = true;
            self.flush("DONE");
        } else if self.elapsed_wall_s >= self.next_flush_s {
            self.next_flush_s += FLUSH_EVERY_S;
            self.flush("CHECKPOINT");
        }
    }

    pub fn flush(&self, tag: &str) {
        let report = self.format_summary(tag);
        for line in report.lines() {
            log::info!("{line}");
        }
        let dir = std::env::temp_dir();
        let txt_path = dir.join("space-timing.txt");
        let csv_path = dir.join("space-timing.csv");
        if std::fs::write(&txt_path, &report).is_ok() && self.write_csv(&csv_path).is_ok() {
            log::info!("[space-bench] wrote {} and {}", txt_path.display(), csv_path.display());
        }
    }

    fn write_csv(&self, path: &PathBuf) -> std::io::Result<()> {
        let mut f = std::io::BufWriter::new(std::fs::File::create(path)?);
        writeln!(
            f,
            "frame,sim_time,zone,gap_ms,think_ms,draw_ms,wait_ms,lod_ms,dyn_ms,encode_ms,furnish_ms,uploads,triangles,calls,shadow_calls,passes"
        )?;
        for s in &self.samples {
            writeln!(
                f,
                "{},{:.3},{},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{},{},{},{},{}",
                s.frame,
                s.sim_time,
                s.zone,
                s.gap_ms,
                s.think_ms,
                s.draw_ms,
                s.wait_ms,
                s.lod_ms,
                s.dyn_ms,
                s.encode_ms,
                s.furnish_ms,
                s.uploads,
                s.triangles,
                s.calls,
                s.shadow_calls,
                s.passes,
            )?;
        }
        Ok(())
    }

    pub fn format_summary(&self, tag: &str) -> String {
        let mut out = String::new();
        let steady: Vec<&Sample> = self.samples.iter().skip(2).filter(|s| s.gap_ms > 0.0).collect();
        if steady.is_empty() {
            return format!("[space-summary] {tag}: no frames recorded yet\n");
        }
        let mut gaps: Vec<f32> = steady.iter().map(|s| s.gap_ms).collect();
        gaps.sort_by(|a, b| a.total_cmp(b));
        let p = |q: f32| gaps[((gaps.len() - 1) as f32 * q).round() as usize];
        let n = steady.len() as f32;
        let over_16 = steady.iter().filter(|s| s.gap_ms > 16.7).count();
        let over_20 = steady.iter().filter(|s| s.gap_ms > 20.0).count();
        let over_33 = steady.iter().filter(|s| s.gap_ms > 33.3).count();
        let avg = |f: fn(&Sample) -> f32| steady.iter().map(|s| f(s)).sum::<f32>() / n;
        let max_of = |f: fn(&Sample) -> f32| steady.iter().map(|s| f(s)).fold(0.0_f32, f32::max);
        let avg_fps = if self.elapsed_wall_s > 0.0 { steady.len() as f64 / self.elapsed_wall_s } else { 0.0 };

        out.push_str(&format!(
            "[space-summary] {tag} frames={} wall={:.1}s fps={:.1} scene={}x{}\n",
            steady.len(),
            self.elapsed_wall_s,
            avg_fps,
            self.scene.0,
            self.scene.1
        ));
        out.push_str(&format!(
            "[space-summary] gap_ms: p50={:.2} p95={:.2} p99={:.2} max={:.2} | >16.7ms={} ({:.1}%) >20ms={} ({:.1}%) >33.3ms={} ({:.1}%)\n",
            p(0.50),
            p(0.95),
            p(0.99),
            *gaps.last().unwrap_or(&0.0),
            over_16,
            100.0 * over_16 as f32 / n,
            over_20,
            100.0 * over_20 as f32 / n,
            over_33,
            100.0 * over_33 as f32 / n,
        ));
        out.push_str(&format!(
            "[space-summary] phases avg/max ms: think={:.2}/{:.2} draw={:.2}/{:.2} wait={:.2}/{:.2} lod={:.2}/{:.2} dyn={:.2}/{:.2} enc={:.2}/{:.2} furn_max={:.2}\n",
            avg(|s| s.think_ms),
            max_of(|s| s.think_ms),
            avg(|s| s.draw_ms),
            max_of(|s| s.draw_ms),
            avg(|s| s.wait_ms),
            max_of(|s| s.wait_ms),
            avg(|s| s.lod_ms),
            max_of(|s| s.lod_ms),
            avg(|s| s.dyn_ms),
            max_of(|s| s.dyn_ms),
            avg(|s| s.encode_ms),
            max_of(|s| s.encode_ms),
            self.samples.iter().map(|s| s.furnish_ms).fold(0.0_f32, f32::max),
        ));

        for zone in ["start", "ship", "far", "low", "mouth", "tunnel", "cavern", "return", "home"] {
            let mut z: Vec<&Sample> = steady.iter().copied().filter(|s| s.zone == zone).collect();
            if z.is_empty() {
                continue;
            }
            z.sort_by(|a, b| a.gap_ms.total_cmp(&b.gap_ms));
            let zp = |q: f32| z[((z.len() - 1) as f32 * q).round() as usize].gap_ms;
            let max_tri = z.iter().map(|s| s.triangles).max().unwrap_or(0);
            let max_calls = z.iter().map(|s| s.calls).max().unwrap_or(0);
            let ups: u32 = z.iter().map(|s| s.uploads).sum();
            out.push_str(&format!(
                "[space-zone] {:7} n={:4} p50={:5.2} p95={:5.2} max={:6.2}ms max_tri={:6} max_calls={:3} uploads={}\n",
                zone,
                z.len(),
                zp(0.50),
                zp(0.95),
                z.last().map_or(0.0, |s| s.gap_ms),
                max_tri,
                max_calls,
                ups,
            ));
        }

        let mut worst: Vec<&Sample> = steady;
        worst.sort_by(|a, b| b.gap_ms.total_cmp(&a.gap_ms));
        for s in worst.into_iter().take(10) {
            out.push_str(&format!(
                "[space-worst] f={:5} t={:5.1}s zone={:7} gap={:6.2}ms think={:.2} draw={:.2} wait={:.2} lod={:.2} dyn={:.2} enc={:.2} up={} tri={} calls={} sh={}\n",
                s.frame,
                s.sim_time,
                s.zone,
                s.gap_ms,
                s.think_ms,
                s.draw_ms,
                s.wait_ms,
                s.lod_ms,
                s.dyn_ms,
                s.encode_ms,
                s.uploads,
                s.triangles,
                s.calls,
                s.shadow_calls,
            ));
        }
        out
    }
}
