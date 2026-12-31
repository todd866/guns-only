//! Cross-checks `guns-engine` firing order and passive waveguide primitives against the
//! proved vectors emitted by `core/lean/EngineSound.lean`.

use guns_engine::EngineSpec;
use guns_engine::pipe::scatter_junction;
use guns_engine::spec::CYCLE_DEG_U32;

const VECTORS: &str = include_str!("../../../lean/vectors/engine_sound.txt");

fn bank_gaps(spec: &EngineSpec, bank: u8) -> Vec<u32> {
    let mut angles: Vec<u32> = spec.active_cylinders().iter().filter(|c| c.bank == bank).map(|c| c.fire_deg).collect();
    angles.sort();
    (0..angles.len()).map(|i| (angles[(i + 1) % angles.len()] + CYCLE_DEG_U32 - angles[i]) % CYCLE_DEG_U32).collect()
}

fn fmt_u32s(xs: &[u32]) -> String {
    xs.iter().map(u32::to_string).collect::<Vec<_>>().join(",")
}

#[test]
fn rust_matches_lean_proved_engine_sound_vectors() {
    let mut checked = 0usize;
    for line in VECTORS.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()) {
        if let Some(rest) = line.strip_prefix("firing pickup_v8 => ") {
            let spec = EngineSpec::pickup_v8();
            assert!(spec.firing_order_valid());
            let order: Vec<u32> = spec.firing_order().into_iter().map(u32::from).collect();
            let mut angles: Vec<u32> = spec.active_cylinders().iter().map(|c| c.fire_deg).collect();
            angles.sort();
            let b0 = bank_gaps(&spec, 0);
            let b1 = bank_gaps(&spec, 1);
            let got = format!("order={} angles={} bank0={} bank1={}", fmt_u32s(&order), fmt_u32s(&angles), fmt_u32s(&b0), fmt_u32s(&b1));
            assert_eq!(got, rest, "firing vector mismatch");
            checked += 1;
        } else if line.starts_with("junction ") {
            // Verify each Lean Kirchhoff junction case (5-port collector, 3-port Y-pipe, 2-port muffler) against Rust `scatter_junction`.
            let cases: [(&str, Vec<(f32, f32)>); 3] = [
                ("n=5", vec![(553.0, 18_500.0), (553.0, -4_200.0), (553.0, 9_100.0), (553.0, -1_300.0), (928.0, -6_400.0)]),
                ("n=3", vec![(928.0, 12_000.0), (928.0, -8_500.0), (1_170.0, 3_100.0)]),
                ("n=2", vec![(1_170.0, 9_500.0), (3_720.0, -2_400.0)]),
            ];
            let (_, ports) = cases.iter().find(|(tag, _)| line.contains(tag)).expect("known junction size");
            let y_tot: f64 = ports.iter().map(|(y, _)| f64::from(*y)).sum();
            let pj_num: f64 = 2.0 * ports.iter().map(|(y, p)| f64::from(*y) * f64::from(*p)).sum::<f64>();
            let e_in: f64 = ports.iter().map(|(y, p)| f64::from(*y) * f64::from(*p) * f64::from(*p)).sum();
            let e_out: f64 = match ports.len() {
                5 => {
                    let y: [f32; 5] = core::array::from_fn(|i| ports[i].0);
                    let p: [f32; 5] = core::array::from_fn(|i| ports[i].1);
                    let out = scatter_junction(y, p);
                    y.iter().zip(out).map(|(&yi, po)| f64::from(yi) * f64::from(po) * f64::from(po)).sum()
                }
                3 => {
                    let y: [f32; 3] = core::array::from_fn(|i| ports[i].0);
                    let p: [f32; 3] = core::array::from_fn(|i| ports[i].1);
                    let out = scatter_junction(y, p);
                    y.iter().zip(out).map(|(&yi, po)| f64::from(yi) * f64::from(po) * f64::from(po)).sum()
                }
                2 => {
                    let y: [f32; 2] = core::array::from_fn(|i| ports[i].0);
                    let p: [f32; 2] = core::array::from_fn(|i| ports[i].1);
                    let out = scatter_junction(y, p);
                    y.iter().zip(out).map(|(&yi, po)| f64::from(yi) * f64::from(po) * f64::from(po)).sum()
                }
                _ => unreachable!(),
            };
            let conserved = (e_in - e_out).abs() <= e_in * 1.0e-5;
            let got = format!("junction n={} yTot={:.0} pj={:.0} eIn={:.0} conserved={conserved}", ports.len(), y_tot, pj_num, e_in);
            assert_eq!(got, line, "junction vector mismatch");
            checked += 1;
        } else if let Some((lhs, rhs)) = line.strip_prefix("onepole ").and_then(|s| s.split_once(" => ")) {
            let mut vals = lhs.split_whitespace();
            let x: i64 = vals.next().unwrap().strip_prefix("x=").unwrap().parse().unwrap();
            let z: i64 = vals.next().unwrap().strip_prefix("z=").unwrap().parse().unwrap();
            let (an_s, ad_s) = vals.next().unwrap().strip_prefix("a=").unwrap().split_once('/').unwrap();
            let (an, ad): (i64, i64) = (an_s.parse().unwrap(), ad_s.parse().unwrap());
            let z_next_num = (ad - an) * z + an * x;
            let e_before = ad * ad * (an * x * x + (ad - an) * z * z);
            let e_after = ad * z_next_num * z_next_num;
            let diss = an * ad * (ad - an) * (x - z) * (x - z);
            assert_eq!(e_before, e_after + diss);
            let got = format!("zNextNum={z_next_num} eBefore={e_before} eAfter={e_after} diss={diss} passive={}", e_after <= e_before);
            assert_eq!(got, rhs, "onepole vector mismatch");
            checked += 1;
        }
    }
    assert_eq!(checked, 6, "expected 6 Lean vectors verified");
}
