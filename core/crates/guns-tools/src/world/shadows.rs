//! Keep the same patch of runway under the shadow as the jet climbs.
//! A passing jet can be well out of view in the low sun.
use guns_core::{Frame, JetFrame, JetId, JetKind, Quat, V3, units::deg};
use guns_render::{Camera, Scene, Seat, TimeOfDay, Weather};
use guns_world::runway;

pub(super) fn pictures(mut draw: impl FnMut(&str, &Scene<'_>)) {
    let heading = deg(runway::HEADING_DEG);
    let at = runway::THRESHOLD + V3::from_heading(heading, 0.0) * 650.0;
    let camera = Camera {
        eye: at + V3::UP * 58.0,
        att: Quat::from_heading_pitch_bank(heading, deg(-90.0), 0.0),
        fov_y: deg(53.0),
        near: 0.5,
    };
    for when in [TimeOfDay::Morning, TimeOfDay::Evening] {
        let light = when.light();
        for feet in [100, 500, 1500] {
            let agl = f64::from(feet) * 0.3048;
            let player = JetFrame {
                id: JetId(1), kind: JetKind::F22, pos: at + light.sun * (agl / light.sun.y),
                att: Quat::from_heading_pitch_bank(heading, 0.0, 0.0), agl, ..Default::default()
            };
            let frame = Frame { player, ..Default::default() };
            let scene = Scene { camera, seat: Seat::Outside, light, weather: Weather::default(), time: 1.0, exposure: 1.0, frame: &frame };
            draw(&format!("shadow-{}-{feet}", when.name()), &scene);
        }
    }
}
