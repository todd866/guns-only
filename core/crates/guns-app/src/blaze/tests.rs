use super::*;
use guns_render::guns_life::fire::{Jet, Stream};

fn air() -> Air { Air { wind: v3(2.0, 0.0, 1.0), cold: -6.0, drought: 0.3 } }

#[test]
fn a_shed_that_nobody_helps_is_lost_and_one_that_is_hosed_is_not() {
    let (mut alone, mut helped) = (
        Blaze::begin(Site::Shed, 7, &crate::Plain, air(), Tuning::default()),
        Blaze::begin(Site::Shed, 7, &crate::Plain, air(), Tuning::default()),
    );
    assert!(alone.outcome().is_none(), "somebody has only just noticed it");
    let stand = alone.middle() + v3(0.0, 1.5, 17.0);
    let mut first = None;
    for tick in 0..120 * 900u32 {
        alone.step(&crate::Plain);
        // Whoever holds the hose looks for the hottest place again twice a second.
        if tick % 60 == 0 {
            first = helped.fire.cells().iter().max_by(|a, b| (a.flame + 0.4 * a.coals).total_cmp(&(b.flame + 0.4 * b.coals))).map(|c| c.at);
        }
        if let Some(aim) = first.and_then(|to| Jet::aim(stand, to, V3::ZERO, helped.fire.air.wind, Stream::Hose)) {
            helped.spray.pour(&Jet::from_nozzle(stand, aim, V3::ZERO, Stream::Hose), 0);
        }
        helped.step(&crate::Plain);
        if helped.outcome().is_some() && alone.outcome().is_some() { break; }
    }
    println!("alone {:?} after {:.0} s, helped {:?} after {:.0} s", alone.outcome(), alone.going(), helped.outcome(), helped.going());
    assert!(matches!(helped.outcome(), Some(Outcome::Saved(left)) if left > 0.6), "{:?}", helped.outcome());
    assert!(alone.fire.lost() > helped.fire.lost() + 0.3);
}

#[test]
fn hillside_left_alone_crosses_the_slope_in_about_eight_minutes_and_takes_the_cabins() {
    let mut blaze = Blaze::begin(Site::Hillside, 7, &crate::Plain, hillside::air(), Tuning::default());
    let mut cabins_hit = None;
    for sec in 1..=720 {
        for _ in 0..120 {
            blaze.step(&crate::Plain);
        }
        if cabins_hit.is_none() && blaze.fire.homes_lost() > 0.01 {
            cabins_hit = Some(sec);
        }
        if sec % 60 == 0 {
            println!(
                "t={sec:3}s slope_standing={:.1}% homes_lost={:.1}% burning={} power={:.0}kW",
                blaze.slope_standing() * 100.0,
                blaze.fire.homes_lost() * 100.0,
                blaze.fire.burning(),
                blaze.fire.power(),
            );
        }
    }
    println!("cabins first hit at {:?} s, final homes_lost={:.1}%", cabins_hit, blaze.fire.homes_lost() * 100.0);
    assert!(cabins_hit.is_some(), "fire never reached cabins");
    assert!(blaze.fire.homes_lost() > 0.25, "cabins did not burn: {:.1}%", blaze.fire.homes_lost() * 100.0);
}
