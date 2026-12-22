//! Boats and float planes, on any water wide enough.

use crate::chance::{between, hash, pick};
use crate::country::Country;
use crate::picture::Shape;
use crate::route::{Lay, Manner, Route, Surface};
use crate::traffic::{Road, Vehicle};
use guns_core::V3;
use guns_core::math::{TAU, sin_cos, smoothstep};

/// How far the water goes on round a place, metres, up to a kilometre.
fn room(p: [f64; 2], land: &dyn Country) -> f64 {
    let level = land.height(p[0], p[1]);
    let wet = |r: f64| {
        (0..10).all(|k| {
            let (s, c) = sin_cos(k as f64 * TAU / 10.0);
            let q = [p[0] + s * r, p[1] + c * r];
            land.cover(q[0], q[1]).water > 0.8 && (land.height(q[0], q[1]) - level).abs() < 1.5
        })
    };
    [35.0, 70.0, 140.0, 280.0, 560.0, 1_000.0].into_iter().take_while(|r| wet(*r)).last().unwrap_or(0.0)
}

pub fn at_spot(p: [f64; 2], seed: u32, land: &dyn Country, out: &mut Vec<Road>) {
    if land.cover(p[0], p[1]).water < 0.9 {
        return;
    }
    let room = room(p, land);
    let own = |what: i32| pick(seed, 0, what);
    if room >= 560.0 && own(1) < 0.45 {
        out.push(float_plane(p, room.min(700.0), own(2) * TAU, seed, land));
    } else if room >= 35.0 && own(1) < 0.7 {
        // Round and about, or hardly moving with the lines out.
        let fishing = own(3) < 0.4 || room < 100.0;
        let (a, b) = (room * between(seed, 0, 4, 0.5, 0.85), room * between(seed, 0, 5, 0.3, 0.7));
        let (t, u) = sin_cos(own(6) * TAU);
        let ring: Vec<[f64; 2]> = (0..48)
            .map(|k| {
                let (s, c) = sin_cos(k as f64 / 48.0 * TAU);
                [p[0] + a * c * u - b * s * t, p[1] + a * c * t + b * s * u]
            })
            .collect();
        let manner = Manner { top: if fishing { 0.8 } else { between(seed, 0, 7, 6.0, 11.0) }, ..Manner::road(Surface::Water, 8.0) };
        let route = Route::round(&ring, 6.0, &manner, land);
        let ahead = own(8) * route.period();
        out.push(Road { route: route.into(), vehicles: vec![Vehicle::new(Shape::Boat, ahead, hash(seed as i32, 8, 3))], train: None });
    }
}

/// Down onto the water, a run along it, up again and round.
fn float_plane(p: [f64; 2], reach: f64, lie: f64, seed: u32, land: &dyn Country) -> Road {
    let level = land.height(p[0], p[1]);
    let ahead = V3::from_heading(lie, 0.0);
    let right = V3 { x: ahead.z, y: 0.0, z: -ahead.x };
    let (run, wide) = (reach * 0.9, 260.0);
    let half_turn = core::f64::consts::PI * wide;
    let round = 4.0 * run + 2.0 * half_turn;
    let steps = (round / 8.0) as usize;
    let lay: Vec<Lay> = (0..steps)
        .map(|k| {
            let d = round * k as f64 / steps as f64;
            // Along the water, a turn to the right, back beside it, and another turn.
            let (along, across) = if d < 2.0 * run {
                (d - run, 0.0)
            } else if d < 2.0 * run + half_turn {
                let (s, c) = sin_cos((d - 2.0 * run) / wide);
                (run + wide * s, wide * (1.0 - c))
            } else if d < 4.0 * run + half_turn {
                (run - (d - 2.0 * run - half_turn), 2.0 * wide)
            } else {
                let (s, c) = sin_cos((d - 4.0 * run - half_turn) / wide);
                (-run - wide * s, wide * (1.0 + c))
            };
            let at = [p[0] + ahead.x * along + right.x * across, p[1] + ahead.z * along + right.z * across];
            let flying = smoothstep(d, 1.75 * run, 2.0 * run + half_turn) * (1.0 - smoothstep(d, 4.0 * run, round));
            let floor = if flying > 0.3 { land.height(at[0], at[1]) + 30.0 * flying } else { level };
            let slow = smoothstep(d, 0.0, 0.5 * run) * (1.0 - smoothstep(d, 0.9 * run, run));
            Lay { at, side: 0.0, top: 33.0 - 27.0 * slow, dust: 0.0, height: Some((level + 70.0 * flying).max(floor)) }
        })
        .collect();
    let route = Route::laid(&lay, Surface::Water, &Manner { corner: 7.0, push: 2.2, brake: 2.4, ..Manner::road(Surface::Water, 33.0) }, land, true);
    let vehicles = vec![Vehicle::new(Shape::FloatPlane, pick(seed, 0, 9) * route.period(), hash(seed as i32, 9, 3))];
    Road { route: route.into(), vehicles, train: None }
}
