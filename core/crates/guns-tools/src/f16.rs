//! Repeatable vertical-plane flight checks. No scene or display is needed.
use guns_core::units::{FT, LBF, to_deg, to_ft, to_kt};
use guns_core::{DT, TICK_HZ};
use guns_flight::f16::Flight;

pub fn run() {
    println!("alt_ft,tas_kt,alpha_deg,tail_deg,lever,thrust_lbf,drift_ft_10s");
    for feet in [1000.,10000.,20000.,30000.] {
        for fps in [502.,650.,800.] {
            let t = Flight::level(feet*FT,fps*FT).expect("no level trim");
            let mut f = t.flight;
            let start = f.loads(t.tail).unwrap();
            for _ in 0..10*TICK_HZ { f.step(t.tail,t.lever).expect("departed trim"); }
            let drift = to_ft(f.height-t.flight.height);
            println!("{feet:.0},{:.2},{:.4},{:.4},{:.5},{:.1},{drift:.6}",
                to_kt(f.speed),to_deg(t.flight.pitch),to_deg(t.tail),t.lever,start.thrust/LBF);
            assert!(drift.abs()<0.04 && (f.speed-t.flight.speed).abs()<0.01);
        }
    }

    // Two independent transients from the same equilibrium. Leave the
    // stabilator fixed during the throttle sweep to expose any pitching.
    let t = Flight::level(1000.*FT,502.*FT).unwrap();
    println!("run,seconds,alt_ft,tas_kt,alpha_deg,pitch_rate_deg_s,power,thrust_lbf");
    for run in ["tail","engine"] {
        let mut f = t.flight;
        let seconds = if run=="tail" { 3 } else { 8 };
        for i in 0..=seconds*TICK_HZ {
            let time = f64::from(i)*DT;
            let lever = if run=="engine" && time<5.0 { 1.0 } else { t.lever };
            let tail = if run=="tail" && time<0.25 { t.tail-guns_core::units::deg(1.0) } else { t.tail };
            if i%(TICK_HZ/4)==0 {
                let loads = f.loads(tail).unwrap();
                println!("{run},{time:.2},{:.2},{:.3},{:.4},{:.4},{:.3},{:.1}",
                    to_ft(f.height),to_kt(f.speed),to_deg(f.pitch-f.path),to_deg(f.pitch_rate),f.power,loads.thrust/LBF);
            }
            if i<seconds*TICK_HZ { f.step(tail,lever).expect("left the data envelope"); }
        }
    }
}
