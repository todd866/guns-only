//! Save the unrounded times. Only compare the same flights, on the same graphics card.
use std::collections::BTreeMap;
use std::fmt::{self, Write};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Spread([f64; 4]);

impl fmt::Display for Spread {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self([middle, late, later, worst]) = self;
        write!(f, "{middle:6.2} {late:6.2} {later:6.2} {worst:6.2}")
    }
}

pub(super) fn spread(mut ms: Vec<f64>) -> Spread {
    ms.sort_by(f64::total_cmp);
    Spread([0.5, 0.95, 0.99, 1.0].map(|share| ms[((ms.len() - 1) as f64 * share).round() as usize]))
}

#[derive(Debug, PartialEq)]
pub(super) struct Report {
    mode: String,
    adapter: String,
    rows: BTreeMap<String, [Spread; 3]>,
}

impl Report {
    pub(super) fn new(frames: usize, life: bool, panes: bool, baked: bool) -> Self {
        let mode = format!("{frames} frames life={life} panes={panes} baked={baked}");
        Self { mode, adapter: String::new(), rows: BTreeMap::new() }
    }

    pub(super) fn device(&mut self, hardware: bool, name: String) -> Result<(), String> {
        let class = if hardware { "gpu" } else { "unverified" };
        let adapter = format!("{class} {name}");
        if !self.adapter.is_empty() && self.adapter != adapter {
            return Err("graphics device changed during the run".into());
        }
        self.adapter = adapter;
        Ok(())
    }

    pub(super) fn record(&mut self, key: String, row: [Spread; 3], again: bool) {
        if again {
            let before = self.rows[&key][0].0[0];
            if row[0].0[0] > before * 1.05 {
                eprintln!("The repeat of {key} took over 5% longer. Check for heating.");
            }
            return;
        }
        assert!(self.rows.insert(key, row).is_none());
    }

    fn check(&self) -> Result<(), String> {
        if self.rows.is_empty() || self.mode.is_empty() || self.adapter.is_empty() {
            return Err("missing run details or no views measured".into());
        }
        for (key, row) in &self.rows {
            if key.is_empty() || row[0].0[0] <= 0.0 || row.iter().any(|s| {
                !s.0.is_sorted() || s.0.iter().any(|ms| !ms.is_finite() || *ms < 0.0)
            }) {
                return Err(format!("invalid timings for {key}"));
            }
        }
        Ok(())
    }

    pub(super) fn slower_than(&self, base: &Self) -> Result<Vec<String>, String> {
        for run in [base, self] {
            run.check()?;
            let name = run.adapter.to_ascii_lowercase();
            if !name.starts_with("gpu ") || ["swiftshader", "llvmpipe", "lavapipe", "softpipe", "warp", "basic render", "software raster", "apple software"]
                .iter().any(|s| name.contains(s)) {
                return Err(format!("no judgement on a software or unverified device ({})", run.adapter));
            }
        }
        if self.adapter != base.adapter {
            return Err(format!("graphics devices or drivers differ: {} / {}", base.adapter, self.adapter));
        }
        if self.mode != base.mode || !self.rows.keys().eq(base.rows.keys()) {
            return Err("run lengths, settings, views or scene sizes differ".into());
        }
        let mut slower = Vec::new();
        for (key, row) in &self.rows {
            let before = base.rows[key][0].0[0];
            let now = row[0].0[0];
            if now > before * 1.05 {
                let change = (now / before - 1.0) * 100.0;
                let [flow, cpu, gpu] = row;
                slower.push(format!("{key} {before:.3} -> {now:.3} ms (+{change:.2}%), p95 {:.2}, processor {:.2}, graphics {:.2} ms",
                    flow.0[1], cpu.0[0], gpu.0[0]));
            }
        }
        Ok(slower)
    }

    fn encode(&self) -> String {
        let mut text = format!("guns-time-v1\t{}\t{}\t{}\n", self.mode, self.adapter, self.rows.len());
        for (key, row) in &self.rows {
            text.push_str(key);
            for ms in row.iter().flat_map(|s| s.0) {
                write!(text, "\t{ms}").unwrap();
            }
            text.push('\n');
        }
        text
    }

    pub(super) fn write(&self, path: &Path) -> Result<(), String> {
        use std::io::Write;
        self.check()?;
        std::fs::File::create_new(path).and_then(|mut f| f.write_all(self.encode().as_bytes()))
            .map_err(|e| format!("{}: {e}", path.display()))
    }

    pub(super) fn read(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::decode(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    fn decode(text: &str) -> Result<Self, String> {
        let mut lines = text.lines();
        let header: Vec<_> = lines.next().unwrap_or_default().split('\t').collect();
        let ["guns-time-v1", mode, adapter, count] = header.as_slice() else { return Err("unknown timing file".into()) };
        let mut run = Self { mode: mode.to_string(), adapter: adapter.to_string(), rows: BTreeMap::new() };
        for line in lines {
            let mut fields = line.split('\t');
            let key = fields.next().unwrap_or_default();
            let mut row = [Spread([0.0; 4]); 3];
            for ms in row.iter_mut().flat_map(|s| &mut s.0) {
                *ms = fields.next().and_then(|v| v.parse().ok()).ok_or_else(|| format!("invalid row for {key}"))?;
            }
            if fields.next().is_some() || run.rows.insert(key.to_string(), row).is_some() {
                return Err(format!("extra columns or repeated row for {key}"));
            }
        }
        if count.parse::<usize>().ok() != Some(run.rows.len()) || !text.ends_with('\n') {
            return Err("incomplete timing file".into());
        }
        run.check()?;
        Ok(run)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run() -> Report {
        let mut r = Report::new(300, true, false, false);
        r.device(true, "Metal IntegratedGpu A".into()).unwrap();
        for view in ["canyon", "forest", "cockpit"] {
            r.record(format!("mac-0.60 {view} 1536x998"), [Spread([10.0, 12.0, 13.0, 15.0]); 3], false);
        }
        r
    }

    #[test]
    fn shares_are_read_from_the_sorted_list() {
        let row = spread((0..=100).rev().map(f64::from).collect()).to_string();
        assert_eq!(row.split_whitespace().collect::<Vec<_>>(), ["50.00", "95.00", "99.00", "100.00"]);
    }

    #[test]
    fn round_trip_and_a_warm_repeat_leave_the_first_run_intact() {
        let mut r = run();
        let first = Report::decode(&r.encode()).unwrap();
        r.record("mac-0.60 canyon 1536x998".into(), [Spread([30.0; 4]); 3], true);
        assert_eq!(first, r);
        assert!(r.slower_than(&first).unwrap().is_empty());
    }

    #[test]
    fn names_every_view_over_five_percent_and_only_those() {
        let mut r = run();
        for (row, ms) in r.rows.values_mut().zip([10.5, 10.5001, 20.0]) {
            row[0] = Spread([ms; 4]);
        }
        let slower = r.slower_than(&run()).unwrap();
        assert_eq!(slower.len(), 2);
        assert!(slower[0].contains("cockpit") && slower[1].contains("forest"));
    }

    #[test]
    fn refuses_software_on_either_side_and_mismatched_devices() {
        for name in ["unverified Cpu", "gpu SwiftShader", "gpu llvmpipe", "gpu Apple Software Renderer"] {
            let mut r = run();
            r.adapter = name.into();
            assert!(r.slower_than(&r).is_err());
            assert!(run().slower_than(&r).unwrap_err().contains("software"));
            assert!(r.slower_than(&run()).unwrap_err().contains("software"));
        }
        let mut r = run();
        assert!(r.device(true, "Metal DiscreteGpu B".into()).is_err());
        r.adapter.push('B');
        assert!(r.slower_than(&run()).is_err());
    }

    #[test]
    fn refuses_missing_views_different_workloads_and_bad_files() {
        let mut r = run();
        r.mode.push_str(" other");
        assert!(r.slower_than(&run()).is_err());
        let mut r = run();
        r.rows.pop_first();
        assert!(r.slower_than(&run()).is_err());
        let text = r.encode();
        for bad in [text.replace("\t10", "\tNaN"), text.replace("\t10", "\t-1"), text.replace("\t10", "\t20"),
            format!("{text}{}", text.lines().nth(1).unwrap()), text[..text.len()-3].to_string(), format!("{}\n", text.lines().take(2).collect::<Vec<_>>().join("\n")), String::new()] {
            assert!(Report::decode(&bad).is_err());
        }
    }
}
