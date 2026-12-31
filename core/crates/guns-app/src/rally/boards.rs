//! Flexible chevrons are scenery. They never change the road or the ghost tape.

use super::{Body, Land, Note, Quat, Shape, V3, v3};
use crate::course::{Line, bends::{Sharp, What, bent}};
use crate::wheels::under::Near;
use guns_core::math::{PI, atan2, sin_cos, wrap_pi};

pub(super) fn place(line: &Line, notes: &[Note], land: &dyn Land, near: &mut Near) -> Vec<Body> {
    let mut boards = Vec::<Body>::new();
    for note in notes {
        let What::Bend { right, sharp: Sharp::Tight | Sharp::Hairpin, .. } = note.what else { continue };
        let hand = if right { 1. } else { -1. };
        // Follow the actual turning part of a long bend. On tighter sections
        // the same change of heading calls for a shorter gap between boards.
        let mut along = note.from + 4.;
        let mut last = None;
        while along < note.to {
            let m = along;
            along += 2.;
            if m < 40. || hand*bent(line,m) < 1./60. { continue; }
            if let Some(prev) = last
                && (m-prev < 8. || (m-prev < 22. && hand*line.turns(prev,m) < 0.44)) {
                continue;
            }
            let ([x,z], heading) = line.at(m);
            let (s,c) = sin_cos(heading);
            let outside = -hand*(0.5*line.wide(m)+1.6);
            let (x,z) = (x+c*outside,z-s*outside);
            let (where_at,off) = line.nearest([x,z],m,line.length());
            if off.abs() < 0.5*line.wide(where_at)+1. || off*hand >= 0. { continue; }
            let ground = land.height(x,z);
            near.look(v3(x,ground,z),land);
            let at = v3(x,near.footing([x,z],ground,land,None).height,z);
            if boards.iter().any(|b| (b.at-at).length() < 7.) { continue; }
            // Aim the broad face at the approach. Flip the post for a left bend.
            // Keep the arrow pointing inwards even where the road folds
            // back on itself and the approach is nearly side-on.
            let ([ax,az],_) = line.at(where_at-18.);
            let tangent = line.at(where_at).1;
            let facing = wrap_pi(atan2(x-ax,z-az)-tangent).clamp(-1.15,1.15);
            let yaw = tangent + facing + if right { 0. } else { PI };
            boards.push(Body { shape: Shape::Chevron, at, turn: Quat::from_heading_pitch_bank(yaw,0.,0.),
                tint: [1.;3], pose: [0.;4], scale: 1., vel: V3::ZERO });
            last = Some(m);
        }
    }
    // Keep the existing bend warnings first. A missed pair is preferable
    // to hiding a chevron on a short approach or a folded switchback.
    for (arch, direction, tint) in [
        (super::racer::ARCH, 1., [0.012, 0.65, 0.43]),
        (line.length() - 0.5, -1., [0.95, 0.105, 0.024]),
    ] {
        for gap in [12., 28., 50.] {
            let m = arch + direction * gap;
            let Some(pair) = flag_pair(line, m) else { continue };
            if pair.iter().any(|&([x,z],_)| boards.iter().any(|b| {
                let d = b.at - v3(x, b.at.y, z);
                d.length_sq() < 7.*7.
            })) { continue; }
            for ([x,z],yaw) in pair {
                let ground = land.height(x,z);
                near.look(v3(x,ground,z),land);
                let at = v3(x,near.footing([x,z],ground,land,None).height,z);
                boards.push(Body { shape: Shape::StageFlag, at, turn: Quat::from_heading_pitch_bank(yaw,0.,0.),
                    tint, pose: [0.;4], scale: 0.72, vel: V3::ZERO });
            }
        }
    }
    boards
}

// Both flags point inwards. Check the entire route at each foot, since
// the opposite verge can lie on another leg of the same hairpin.
fn flag_pair(line: &Line, m: f64) -> Option<[([f64;2],f64);2]> {
    if m < super::racer::ARCH + 10. || m > line.length() - 10.5 { return None; }
    let ([x,z], heading) = line.at(m);
    let (s,c) = sin_cos(heading);
    let offset = (0.5 * line.wide(m) + 1.6).max(4.8);
    let pair = [-1.,1.].map(|side| {
        let at = [x+c*side*offset, z-s*side*offset];
        (at, if side > 0. { heading } else { heading + PI })
    });
    for (at,_) in pair {
        let (along, off) = line.nearest(at, m, line.length());
        if off.abs() < 0.5 * line.wide(along) + 1. { return None; }
    }
    Some(pair)
}

#[test]
fn launch_flags_clear_the_verge_and_skip_a_return_lane() {
    let mut line = Line {
        points: (0..=30).map(|i| [0.,4.*i as f64]).collect(),
        heights: vec![0.;31], wide: vec![8.;31],
    };
    let [([left,_],a),([right,_],b)] = flag_pair(&line,28.).unwrap();
    assert!(left < -5. && right > 5. && (a-b-PI).abs() < 1e-6);
    assert!(flag_pair(&line,16.).is_none() && flag_pair(&line,119.).is_none());
    line.points.extend((0..=30).rev().map(|i| [6.,4.*i as f64]));
    line.wide.resize(62,8.);
    line.heights.resize(62,0.);
    assert!(flag_pair(&line,28.).is_none());
}
