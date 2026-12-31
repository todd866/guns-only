//! A few cars near the driver, in eye-relative coordinates. The fragment
//! shader traces simplified bodywork without rendering another camera.
use super::{Body, Rival, Shape, V3};
use crate::land::skyline::Skyline;

// Road cuts from the wheel contact cache, packed for just this pane.
const BEDS: usize = 8;

// One arch and its three pairs of flags. A zero scale ends the list.
const MARKERS: usize = 7;
#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
struct Marker {
    foot: [f32; 4], // eye-relative centre and scale
    axis: [f32; 4], // horizontal normal, arch selector, distance fade
    tint: [f32; 4],
}

#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
struct Bed {
    start: [f32;4], // centre of the near cross section, half width
    axis: [f32;4],  // horizontal heading (x,z), length, dash phase (-1 for gravel)
    plane: [f32;4], // upward normal, lane markings
}

#[derive(Default)]
pub struct MirrorRoad {
    beds: [Bed;BEDS],
    scores: [f64;BEDS],
    count: usize,
}

impl MirrorRoad {
    /// Both ends are measured from this eye in metres. Prefer the road
    /// behind the driver, including the part beneath the mirror itself.
    pub fn add(&mut self, [a,b]: [V3;2], forward: V3, half: f64, bank: f64, paving: Option<f64>, lanes: i8) {
        let d = b-a;
        let length = (d.x*d.x+d.z*d.z).sqrt();
        if length < 0.01 || half <= 0. { return; }
        let along = V3 { x:d.x/length,y:0.,z:d.z/length };
        let right = V3 { x:along.z,y:0.,z:-along.x };
        let closest = a+d*((-a.dot(along)/length).clamp(0.,1.));
        let side = closest.dot(right);
        let ahead = closest.dot(forward).max(0.);
        let score = closest.length_sq()+side*side+3.*ahead*ahead;
        if score > 55.*55. || a.dot(forward).min(b.dot(forward)) > half+2. { return; }
        let i = self.scores[..self.count].partition_point(|s| *s <= score);
        if i == BEDS { return; }
        self.scores.copy_within(i..BEDS-1,i+1);
        self.beds.copy_within(i..BEDS-1,i+1);
        self.scores[i] = score;
        let [x,y,z] = a.to_f32();
        let [nx,ny,nz] = (V3::UP-along*(d.y/length)-right*bank).unit().to_f32();
        self.beds[i] = Bed {
            start:[x,y,z,half as f32],
            axis:[along.x as f32,along.z as f32,length as f32,paving.map_or(-1.,|s| (s%12.) as f32)],
            plane:[nx,ny,nz,f32::from(lanes)],
        };
        self.count = (self.count+1).min(BEDS);
    }
}

const LIMIT: usize = 4;
#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
struct Reflector {
    centre: [f32; 4],
    inverse: [f32; 4],
    half: [f32; 4],
    paint: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct View {
    // Write zeroes over this row when leaving a driving scene.
    header: [f32; 4],
    skyline: Skyline,
    cars: [Reflector; LIMIT],
    beds: [Bed; BEDS],
    markers: [Marker; MARKERS],
    rally: [u32; LIMIT],
}

fn dimensions(shape: Shape) -> Option<[f64; 4]> {
    // Offset from the model origin, half width, half length, height.
    Some(match shape {
        Shape::Car => [1.30, 0.89, 2.18, 1.44],
        Shape::Pickup => [1.65, 0.98, 2.85, 1.88],
        Shape::OwnTruck => [0., 1.0, 2.85, 1.92],
        Shape::RallyCar => [0., 0.88, 2.05, 1.44],
        Shape::Fastback => [0., 0.91, 2.21, 1.36],
        Shape::Estate => [0., 0.93, 2.21, 1.57],
        Shape::Odyssey => [0.015, 0.29, 0.445, 0.36],
        Shape::Buggy => [0.02, 1.07, 1.78, 1.58],
        Shape::Kart => [0.12, 0.59, 0.86, 0.48],
        _ => return None,
    })
}

pub(super) fn anchor(bodies: &[Body], eye: V3, rival: &Rival) -> Option<V3> {
    let mut best = 26. * 26.;
    let mut at = None;
    // A following car can pass directly under the chase camera. It
    // must never replace the driver's car as the reflection origin.
    for (index,b) in bodies.iter().enumerate() {
        if super::road::shell(b.shape) && !rival.parts.contains(&index) {
            let r = (b.at - eye).length_sq();
            if r < best {
                best = r;
                at = Some(b.at);
            }
        }
    }
    at
}

impl View {
    pub fn road(mut self, road: &MirrorRoad) -> Self {
        self.header[2] = road.count as f32;
        self.beds = road.beds;
        self
    }

    pub fn new<'a>(skyline: Skyline, bodies: impl IntoIterator<Item = &'a Body>, eye: V3, at: V3, rival: &Rival) -> Self {
        let mut markers = [Marker::default(); MARKERS];
        let mut ranges = [80.*80.; MARKERS];
        let mut cars = [Reflector::default(); LIMIT];
        let mut rally = [0; LIMIT];
        let mut distances = [18. * 18.; LIMIT];
        let mut count = 0;
        for (index,b) in bodies.into_iter().enumerate() {
            if matches!(b.shape, Shape::StageArch | Shape::StageFlag) {
                let foot = b.at-eye;
                let d = foot.length_sq();
                if d < ranges[MARKERS-1] && b.scale > 0. {
                    let i = ranges.partition_point(|old| *old <= d);
                    ranges.copy_within(i..MARKERS-1,i+1);
                    markers.copy_within(i..MARKERS-1,i+1);
                    ranges[i] = d;
                    let [x,y,z] = foot.to_f32();
                    let n = b.turn.forward();
                    let [r,g,blue] = b.tint;
                    markers[i] = Marker {
                        foot: [x,y,z,b.scale],
                        axis: [n.x as f32,n.z as f32,u8::from(b.shape == Shape::StageArch) as f32,
                            ((80.-d.sqrt())/16.).min(1.) as f32],
                        tint: [r,g,blue,0.],
                    };
                }
                continue;
            }
            let Some([shift, w, l, h]) = dimensions(b.shape) else { continue };
            let scale = f64::from(b.scale);
            let visibility = rival.visibility(index);
            if scale < 0.25 || visibility == 0. {
                continue;
            }
            let centre = b.at + b.turn.forward() * (shift * scale);
            let d = (centre - at).length_sq();
            // Omit the car supplying the skyline. Keep the closest four
            // independent of drawing order and without allocating per frame.
            if d < 1. || d >= distances[LIMIT - 1] {
                continue;
            }
            let i = distances.partition_point(|old| *old <= d);
            distances.copy_within(i..LIMIT - 1, i + 1);
            cars.copy_within(i..LIMIT - 1, i + 1);
            rally.copy_within(i..LIMIT - 1, i + 1);
            rally[i] = u32::from(b.shape == Shape::RallyCar);
            distances[i] = d;
            let [x, y, z] = (centre - eye).to_f32();
            let q = b.turn.conjugate();
            let [r, g, blue] = b.tint;
            cars[i] = Reflector {
                centre: [x, y, z, b.pose[3]],
                inverse: [q.x as f32, q.y as f32, q.z as f32, q.w as f32],
                half: [(w * scale) as f32, (h * scale) as f32, (l * scale) as f32, (-b.pose[2]).clamp(0., 1.)],
                paint: [r, g, blue, visibility * ((18. - d.sqrt()) / 5.).min(1.) as f32],
            };
            count = (count + 1).min(LIMIT);
        }
        Self { header: [1., count as f32, 0., skyline.wall_count() as f32], skyline, cars, beds:[Bed::default();BEDS], markers, rally }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_core::{Quat, v3};

    #[test]
    fn mirror_planes_follow_grade_camber_and_direction() {
        let mut road = MirrorRoad::default();
        let a = v3(1.,-1.,-2.);
        let b = v3(1.,-2.,-12.);
        road.add([a,a],V3::FORWARD,4.,0.,Some(0.),2);
        road.add([-b,-a+V3::FORWARD*10.],V3::FORWARD,4.,0.,Some(0.),2);
        assert_eq!(road.count,0);
        road.add([a,b],V3::FORWARD,4.,0.05,Some(36.),-2);
        let bed = road.beds[0];
        assert_eq!(bed.start,[1.,-1.,-2.,4.]);
        assert_eq!(bed.axis,[0.,-1.,10.,0.]);
        let [x,y,z,lanes] = bed.plane.map(f64::from);
        let n = v3(x,y,z);
        assert!(n.y > 0.99 && n.dot(b-a).abs() < 1e-6);
        assert!(n.dot(v3(-4.,0.2,0.)).abs() < 1e-6);
        assert_eq!(lanes,-2.);
    }

    #[test]
    fn the_closest_eight_cuts_survive_in_either_order() {
        for reverse in [false,true] {
            let mut road = MirrorRoad::default();
            for i in 0..15 {
                let z = -3.*f64::from(if reverse { 14-i } else { i });
                road.add([v3(0.,-1.,z),v3(0.,-1.,z-3.)],V3::FORWARD,3.,0.,None,0);
            }
            assert_eq!(road.count,8);
            for (i,bed) in road.beds.iter().enumerate() {
                assert_eq!(bed.start[2],-3.*i as f32);
                assert_eq!(bed.axis[3],-1.);
            }
        }
    }

    fn body(shape: Shape, at: V3) -> Body {
        Body { shape, at, turn: Quat::IDENTITY, scale: 1., tint: [0.17, 0.49, 0.6], pose: [0., 0., -0.7, 1.], vel: V3::ZERO }
    }

    #[test]
    fn rally_mirrors_keep_local_flags_and_their_actual_heading() {
        let eye = v3(51473.,816.,-23920.);
        let mut flags = (0..9).map(|i| body(Shape::StageFlag,eye-V3::FORWARD*(10.*f64::from(i+1)))).collect::<Vec<_>>();
        flags[0].turn = guns_core::Quat::from_heading_pitch_bank(core::f64::consts::PI,0.,0.);
        flags[0].scale = 0.72;
        flags.push(body(Shape::StageArch,eye - V3::FORWARD*12.));
        let view = View::new(bytemuck::Zeroable::zeroed(),&flags,eye,eye, &Rival::default());
        assert_eq!(view.markers[0].foot,[0.,0.,-10.,0.72]);
        assert!(view.markers[0].axis[1] < -0.99);
        assert_eq!(view.markers[1].axis[2],1.);
        assert_eq!(view.markers[6].foot[2],-60.);
        let other = eye+V3::FORWARD*65.;
        let second = View::new(view.skyline,&flags,other,other, &Rival::default());
        assert_eq!(second.markers[0].foot[2],-75.);
        assert_eq!(second.markers[2].foot[3],0.);
    }

    #[test]
    fn passing_rival_never_steals_the_camera_or_fades_traffic() {
        let eye = -V3::FORWARD*6.;
        let mut bodies = [body(Shape::RallyCar,V3::ZERO),body(Shape::RallyCar,eye),
            body(Shape::Pickup,V3::RIGHT*8.)];
        let mut rival = Rival { parts: 1..2, opacity: 0.25 };
        assert_eq!(anchor(&bodies,eye,&rival),Some(V3::ZERO));
        let view = View::new(bytemuck::Zeroable::zeroed(),&bodies,eye,V3::ZERO,&rival);
        assert_eq!(view.rally,[1,0,0,0]);
        assert_eq!(view.cars[0].paint[3],0.25);
        assert_eq!(view.cars[1].paint[3],1.);
        bodies[1].at = -V3::FORWARD*15.5;
        let far = View::new(view.skyline,&bodies,eye,V3::ZERO,&rival);
        assert_eq!(far.rally,[0,1,0,0]);
        assert_eq!(far.cars[1].paint[3],0.125);
        rival.opacity = 0.;
        let hidden = View::new(far.skyline,&bodies,eye,V3::ZERO,&rival);
        assert_eq!(hidden.rally,[0;4]);
        assert_eq!(hidden.header[1],1.);
        assert_eq!(hidden.cars[0].paint[3],1.);
    }

    #[test]
    fn each_pane_chooses_its_car_and_keeps_only_four_neighbours() {
        let at = v3(21_540., 0.2, -9_130.);
        let eye = at + v3(3., 1., 0.);
        let mut bodies = vec![body(Shape::Fastback, at), body(Shape::NorthTrim, at), body(Shape::RallyCar, at + V3::RIGHT * 16.)];
        for d in [23., 9., 4., 5., 7., 3.] {
            bodies.push(body(Shape::Car, at + v3(d, 0., -1.30)));
        }
        assert_eq!(anchor(&bodies, eye, &Rival::default()), Some(at));
        assert_eq!(anchor(&bodies, eye + V3::RIGHT * 15., &Rival::default()), Some(at + V3::RIGHT * 16.));
        assert_eq!(anchor(&bodies, eye + V3::UP * 30., &Rival::default()), None);
        let view = View::new(bytemuck::Zeroable::zeroed(), &bodies, eye, at, &Rival::default());
        assert_eq!(view.header, [1., 4., 0., 0.]);
        assert_eq!(view.cars.map(|s| s.centre[0]), [0., 1., 2., 4.]);
        bodies.reverse();
        let reversed = View::new(view.skyline, &bodies, eye, at, &Rival::default());
        assert_eq!(bytemuck::bytes_of(&view), bytemuck::bytes_of(&reversed));
        assert_eq!(size_of::<View>(), 16 + 4096 + 1024 + 8 * 32 + 32 + 4 * 64 + 8 * 48 + MARKERS * 48 + LIMIT * 4);
    }

    #[test]
    fn rc_and_karts_sample_their_own_skyline_and_appear_at_scale_to_other_drivers() {
        for (shape,width) in [(Shape::Odyssey,0.29),(Shape::Kart,0.59),(Shape::Buggy,1.07)] {
            let b = body(shape,v3(4.,0.,0.));
            assert_eq!(anchor(&[b],b.at-V3::FORWARD, &Rival::default()),Some(b.at));
            let own = View::new(bytemuck::Zeroable::zeroed(),&[b],V3::ZERO,b.at, &Rival::default());
            assert_eq!(own.header[1],0.);
            let other = View::new(own.skyline,&[b],V3::ZERO,V3::ZERO, &Rival::default());
            assert_eq!(other.header[1],1.);
            assert_eq!(other.cars[0].half[0],width);
        }
    }

    #[test]
    fn an_oncoming_car_is_centred_between_its_bumpers_and_fades_at_range() {
        let eye = v3(-1., 1., 2.);
        let b = Body { turn: Quat::from_heading_pitch_bank(std::f64::consts::PI, 0., 0.), ..body(Shape::Car, v3(0., 0., 16.8)) };
        let view = View::new(bytemuck::Zeroable::zeroed(), &[b], eye, V3::ZERO, &Rival::default());
        let car = view.cars[0];
        assert_eq!(view.header[1], 1.);
        assert_eq!(car.centre, [1., -1., 13.5, 1.]);
        assert_eq!(car.half[3], 0.7);
        assert_eq!(car.paint, [0.17, 0.49, 0.6, 0.5]);
        let q = car.inverse.map(f64::from);
        let inv = Quat::new(q[3], q[0], q[1], q[2]);
        assert!((inv.rotate(b.turn.forward()) - V3::FORWARD).length() < 1e-6);
        let empty = View::new(view.skyline, &[], eye, V3::ZERO, &Rival::default());
        assert_eq!(empty.header[1], 0.);
        assert_eq!(empty.cars[0].centre, [0.; 4]);
    }
}
