//! What leading puts on the screen: the watch, and a small picture from above of the two of them.

use crate::hud::{AMBER, EDGE, GREEN, QUIET, SAFE, WHITE};
use crate::mission::lead::Lead;
use crate::mission::page::{View, bearing, faded, medal, row};
use crate::mission::push_page::watch;
use guns_core::V3;
use guns_core::units::NM;
use guns_render::overlay::{Align, HEIGHT, Ink, Overlay};

pub(super) fn flying(o: &mut Overlay, v: &View, l: &Lead) {
    if let Some(g) = &v.glass {
        let near = l.off < 16.;
        crate::glass::flight_cue(o, g, if near { "ON YOUR WING" } else { "ADRIFT" }, !near);
    } else {
        watch(o, l.clock());
    }
    let away = (l.middle() - v.jet.pos).flat().length();
    if away > 0.7 * l.hold.reach {
        bearing(o, v, l.middle() + V3::UP * 40.0, &format!("{} {:.0} NM", l.hold.name, (away / NM).max(1.0)));
    }
    if v.glass.is_some() { return; }
    let from = o.mark();
    // Two jets from above, four metres to a step, and a ring where he belongs.
    let (x, y) = (o.width - SAFE - 150.0, 160.0);
    dart(o, [x, y], WHITE);
    let step = |right: f64, ahead: f64| [x + (right as f32 * 2.6).clamp(-90.0, 130.0), y - (ahead as f32 * 2.6).clamp(-90.0, 90.0)];
    let place = step(21.0, -9.0);
    let near = l.off < 16.0;
    o.ring(place, 26.0, 2.6, if near { GREEN } else { QUIET });
    dart(o, step(21.0 + l.way[0], -9.0 + l.way[2]), if near { GREEN } else { AMBER });
    o.text(if near { "ON YOUR WING" } else { "ADRIFT" }, [o.width - SAFE, 292.0], Align::Right, 17.0, if near { GREEN } else { AMBER });
    o.shade_since(from, EDGE);
}

fn dart(o: &mut Overlay, [x, y]: [f32; 2], ink: Ink) {
    for (a, b) in [([0.0, -17.0], [13.0, 11.0]), ([0.0, -17.0], [-13.0, 11.0]), ([13.0, 11.0], [0.0, 5.0]), ([-13.0, 11.0], [0.0, 5.0])] {
        o.line([x + a[0], y + a[1]], [x + b[0], y + b[1]], 3.0, ink);
    }
}

pub(super) fn results(o: &mut Overlay, v: &View, l: &Lead) {
    let solid = (v.run.age as f32 / 0.6).clamp(0.0, 1.0);
    let from = o.mark();
    o.text(v.run.mission.title, [SAFE, 128.0], Align::Left, 52.0, faded(WHITE, solid));
    o.text(&format!("HE WAS ON YOUR WING {:.0}% OF THE WAY", l.share() * 100.0), [SAFE, 184.0], Align::Left, 26.0, faded(WHITE, solid));
    let (name, ink) = medal(v.run.record.medal);
    o.text(name, [SAFE, 230.0], Align::Left, 26.0, faded(ink, solid));
    o.shade_since(from, EDGE);
    if solid >= 1.0 {
        let from = o.mark();
        row(o, v, SAFE + 18.0, HEIGHT - 60.0);
        o.shade_since(from, EDGE);
    }
}
