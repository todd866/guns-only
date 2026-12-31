//! The body pitches on the springs. Its shadow lies on the road through
//! the tyre patches, including while a single inside wheel is in the air.
use super::{Body, Shape, V3};
use guns_core::Quat;

pub(super) fn shell(shape: Shape) -> bool {
    matches!(shape, Shape::Odyssey | Shape::OwnTruck | Shape::RallyCar | Shape::Buggy | Shape::Kart |
        Shape::Estate | Shape::Fastback | Shape::OwnTug)
}

// shade.wgsl applies this weight after combining direct and diffuse
// shadows. Even a fully faded car must stay in the coach branch (> 0.5).
pub(super) fn shadow_tag(opacity: f32, confidence: f32) -> f32 {
    0.625 + 0.375 * (opacity * confidence)
}

pub(super) fn wheel(shape: Shape) -> bool {
    matches!(shape, Shape::OdysseyWheel | Shape::RoadWheel | Shape::TrailWheel | Shape::GravelWheel | Shape::HareWheel | Shape::NorthWheel | Shape::TourWheel)
}

pub(super) fn patch(b: &Body) -> (V3, Quat) {
    let upright = b.turn * Quat::from_axis_angle(V3::RIGHT, f64::from(b.pose[0]));
    let loaded = b.scale * (1. - b.pose[2]);
    (b.at - upright.up() * f64::from(loaded), upright)
}

// Find the contact before changing frame. Tilting the radius with the
// shadow would slide the patch across the bank as the suspension rolls.
pub(super) fn imprint(b: &Body, normal: Option<V3>) -> (V3, Quat) {
    let (foot, wheel) = patch(b);
    let Some(up) = normal.filter(|n| n.dot(wheel.up()) > 0.8) else { return (foot,wheel) };
    let forward = wheel.forward().reject(up).unit();
    (foot, Quat::from_axes(up.cross(forward),up,forward))
}

// car_bodies emits a shell, trim, driver and four wheels. Stop at the
// next shell even if a view has culled parts of the first assembly.
pub(super) fn receiver(body: &Body, following: &[Body]) -> Option<(V3, Quat, f32)> {
    let mut points = [V3::ZERO; 4];
    let mut count = 0;
    let mut probes = [V3::ZERO;4];
    let mut rays = 0;
    for b in following.iter().take(48).take_while(|b| !shell(b.shape)).filter(|b| wheel(b.shape)).take(4) {
        let foot = patch(b).0 - body.at;
        if b.pose[1] > 0. {
            points[count] = foot;
            count += 1;
        } else if !b.pose[3].is_finite() || b.pose[3] <= 0. {
            continue;
        }
        // Beyond droop the suspension ray continues to the ground. Use
        // the four measured heights in axle order only if actual contact
        // alone cannot define a plane. The resulting plane carries no load.
        let gap = if b.pose[1] > 0. { 0. } else { f64::from(b.pose[3]) };
        probes[rays] = foot - body.turn.up()*gap;
        rays += 1;
    }
    let airborne = count == 0;
    if count < 3 {
        points = probes;
        count = rays;
    }
    if count < 3 { return None; }
    let [a,b,c,d] = points;
    // Front left, front right, rear left, rear right. With four contacts
    // take the cross of the diagonals to average both axle slopes.
    let (middle, axis) = if count == 4 {
        ((a+b+c+d)*0.25, (d-a).cross(c-b))
    } else {
        ((a+b+c)*(1./3.), (b-a).cross(c-a))
    };
    let vertical = body.turn.up();
    let mut n = axis.unit_or(V3::ZERO);
    if n.dot(vertical) < 0. { n = -n; }
    let alignment = n.dot(vertical);
    let minimum = if airborne { 0.55 } else { 0.8 };
    if alignment < minimum { return None; }
    let height = middle.dot(n);
    // Let an airborne car project beyond four metres. As the suspension
    // rays become oblique or straddle a ridge, trust the fitted plane less.
    let confidence = if airborne {
        use guns_core::math::smoothstep;
        // Compare measured and fitted distances along the suspension axis.
        let error = points[..count].iter().map(|p| (p.dot(n)-height).abs()).fold(0., f64::max) / alignment;
        smoothstep(alignment,0.55,0.82) * (1.-smoothstep(-height,5.,9.)) * (1.-smoothstep(error,0.18,0.65))
    } else { 1. };
    let valid = if airborne { -9.0..=0. } else { -4.0..=0.55 };
    if !valid.contains(&height) || confidence <= 0. { return None; }
    let forward = body.turn.forward().reject(n).unit();
    Some((body.at + n*height, Quat::from_axes(n.cross(forward), n, forward), confidence as f32))
}

impl super::Life {
    pub(crate) fn tyres(&self, eye: V3) -> crate::land::Tyres {
        impressions(&self.bodies,eye)
    }
}

fn impressions(bodies: &[Body], eye: V3) -> crate::land::Tyres {
    let mut strips = crate::land::Tyres::default();
    let mut distance = [27.*27.;8];
    for b in bodies.iter().filter(|b| wheel(b.shape) && b.pose[1] > 0.) {
        let at = patch(b).0-eye;
        let d = at.length_sq();
        let slot = distance.partition_point(|&other| other <= d);
        if slot == strips.len() { continue; }
        distance[slot..].rotate_right(1);
        strips[slot..].rotate_right(1);
        distance[slot] = d;
        // Stems recover in a fraction of a second. Limit extrapolation
        // through turns and keep a stationary patch under the contact.
        let v = b.vel.flat();
        let trail = v * -0.16_f64.min(2.6 / v.length().max(0.01));
        let [x,y,z] = at.to_f32();
        strips[slot] = [[x,y,z,b.pose[1]], [trail.x as f32, trail.z as f32,
            (1./trail.length_sq().max(0.001)) as f32, 0.22 + 0.62*b.scale]];
    }
    strips
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_core::v3;

    #[test]
    fn rival_shadow_fades_once_even_on_a_partial_receiver() {
        for opacity in [0.,0.01,0.5,1.] {
            for confidence in [0.,0.25,1.] {
                let tag = shadow_tag(opacity,confidence);
                assert!(tag > 0.5 && tag < 1.5);
                let weight = (tag-0.625)/0.375;
                assert!((weight-opacity*confidence).abs()<1e-6);
            }
        }
    }

    fn shell_body() -> Body {
        Body { shape: Shape::Buggy, at: v3(12000.,480.,-32000.), turn: Quat::from_heading_pitch_bank(1.,0.11,0.04),
            scale: 1., tint: [1.;3], pose: [0.;4], vel: V3::ZERO }
    }

    #[test]
    fn road_stays_under_a_rolling_car_with_one_wheel_lifted() {
        let car = shell_body();
        let road = Quat::from_heading_pitch_bank(1.,0.04,-0.09);
        let origin = car.at - road.up()*0.08;
        let tyres = [(-0.8,1.), (0.8,1.), (-0.8,-1.3), (0.8,-1.3)].map(|(x,z)| {
            let upright = car.turn * Quat::from_axis_angle(V3::UP, if x < 0. { 3.4 } else { 0.3 });
            Body { shape: Shape::HareWheel, at: origin + road.rotate(v3(x,0.,z)) + upright.up()*0.38,
                turn: upright * Quat::from_axis_angle(V3::RIGHT,-2.5), scale: 0.4, pose: [2.5,1.,0.05,0.], ..car }
        });
        for tyre in &tyres {
            let (foot,steer) = patch(tyre);
            let (point,mark) = imprint(tyre,Some(road.up()));
            assert_eq!(point,foot);
            assert!((mark.up()-road.up()).length() < 1e-6);
            assert!((mark.forward()-steer.forward().reject(road.up()).unit()).length() < 1e-6);
            for fallback in [None,Some(-road.up())] {
                assert_eq!(imprint(tyre,fallback),(foot,steer));
            }
        }
        for lifted in 0..=4 {
            let mut wheels = tyres;
            if let Some(w) = wheels.get_mut(lifted) {
                w.at.y += 0.3;
                w.pose[1] = 0.;
            }
            let (at,turn,_) = receiver(&car,&wheels).unwrap();
            assert!((at-origin).length() < 1e-6);
            assert!((turn.up()-road.up()).length() < 1e-6);
        }
        for pair in [[0,1],[0,2],[0,3],[1,2],[1,3],[2,3]] {
            let mut wheels = tyres;
            for i in pair {
                let rise = 0.1 + 0.04*i as f64;
                wheels[i].at += car.turn.up()*rise;
                wheels[i].pose[1] = 0.;
                wheels[i].pose[3] = rise as f32;
            }
            let (at,turn,_) = receiver(&car,&wheels).unwrap();
            assert!((at-origin).length() < 1e-6);
            assert!((turn.up()-road.up()).length() < 1e-6);
            assert_eq!(impressions(&wheels,car.at)[2][0][3],0.);
            for wheel in &mut wheels { wheel.pose[1] = 0.; }
            assert!(receiver(&car,&wheels).is_none());
        }
        // Follow a jump through the same bank without stamping the verge.
        for rise in [0.18,0.9,2.4,3.99,4.01,5.8,7.4,8.9,10.] {
            let step = car.turn.up()*rise;
            let flying = Body { at: car.at+step, ..car };
            let free = tyres.map(|b| Body { at:b.at+step, pose:[2.5,0.,0.05,rise as f32], ..b });
            if rise > 9. {
                assert!(receiver(&flying,&free).is_none());
                continue;
            }
            let (at,turn,confidence) = receiver(&flying,&free).unwrap();
            if rise < 4.1 { assert_eq!(confidence,1.); }
            if rise > 5. { assert!(confidence > 0. && confidence < 1.); }
            let mut broken = free;
            broken[0].pose[3] += 3.5;
            assert!(receiver(&flying,&broken).is_none());
            assert!((at-origin).dot(road.up()).abs() < 1e-6);
            assert!((turn.up()-road.up()).length() < 1e-6);
            assert_eq!(impressions(&free,car.at),crate::land::Tyres::default());
        }
        let [a,b,c,d] = tyres;
        assert!(receiver(&car,&[a,b,car,c,d]).is_none());
        assert!(receiver(&car,&[a,a,a]).is_none());
    }

    #[test]
    fn only_loaded_tyres_press_the_verge_and_each_view_gets_the_nearest() {
        let car = shell_body();
        let mut b = Body { shape: Shape::HareWheel, scale: 0.4, ..car };
        assert_eq!(impressions(&[b],car.at),crate::land::Tyres::default());
        b.pose[1] = 1.;
        let stopped = impressions(&[b],car.at);
        assert_eq!(stopped[0][1][..2], [0.,0.]);
        assert!(stopped[0][1][2].is_finite());
        b.vel = V3::FORWARD * 40.;
        let line: [Body;12] = core::array::from_fn(|i| Body { at: car.at + V3::RIGHT*i as f64, ..b });
        for eye in [patch(&line[0]).0,patch(&line[11]).0] {
            let strips = impressions(&line, eye);
            assert_eq!(strips[0][0][0],0.);
            assert_eq!(strips[7][0][0].abs(),7.);
            assert_eq!(strips[0][1][1],-2.6);
        }
        assert_eq!(impressions(&line, car.at + V3::UP*40.),crate::land::Tyres::default());
    }
}
