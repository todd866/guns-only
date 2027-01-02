//! The cars that stand in the car parks. From afar each is two boxes among the buildings. The nearest few are drawn as cars
//! instead, with the snow of the last night on them, and buildings.wgsl leaves their boxes out.

use guns_core::{Quat, V3, v3};
use guns_life::{Body, Shape};
use guns_world::Ground;

use super::bake::{chance, hash};

/// One of them, wherever it is on the map.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Parked {
    at: [f32; 3],
    heading: f32,
    pitch: f32,
    bank: f32,
    tint: [f32; 3],
    /// What sort it is, as `car_sort` of buildings.wgsl has it, and four more if it has stood there all night.
    sort: u32,
}

/// Its paint: the same as `wall_color` of buildings.wgsl gives to its boxes.
pub fn paint(a: f32, b: f32) -> [f32; 3] {
    let mix = |p: [f32; 3], q: [f32; 3]| core::array::from_fn(|k| p[k] + (q[k] - p[k]) * b);
    match a {
        a if a < 0.16 => [0.055, 0.10, 0.20],
        a if a < 0.24 => [0.24, 0.045, 0.035],
        a if a < 0.46 => mix([0.045, 0.05, 0.055], [0.13, 0.135, 0.14]),
        a if a < 0.54 => [0.050, 0.115, 0.085],
        a if a < 0.60 => [0.30, 0.215, 0.12],
        a if a < 0.78 => mix([0.21, 0.225, 0.24], [0.36, 0.37, 0.38]),
        _ => mix([0.50, 0.50, 0.50], [0.66, 0.66, 0.64]),
    }
}

impl Parked {
    /// `row` is where its boxes stand in their square, sixteenths of a metre east and north, from which the shader works out
    /// their looks.
    pub(super) fn new(ground: &Ground, at: V3, heading: f64, row: [i16; 2]) -> Parked {
        let h = hash(row[0].into(), row[1].into(), 700);
        let (a, b) = (chance(h), chance(hash((h & 0xffff) as i32, 3, 701)));
        let (ahead, right) = (V3::from_heading(heading, 0.0), V3::from_heading(heading + core::f64::consts::FRAC_PI_2, 0.0));
        let height = |p: V3| ground.height(p.x, p.z);
        let fl = height(at + ahead * 1.35 - right * 0.82);
        let fr = height(at + ahead * 1.35 + right * 0.82);
        let rl = height(at - ahead * 1.35 - right * 0.82);
        let rr = height(at - ahead * 1.35 + right * 0.82);
        let pitch = guns_core::math::atan2(0.5 * (fl + fr) - 0.5 * (rl + rr), 2.7);
        let bank = guns_core::math::atan2(0.5 * (fl + rl) - 0.5 * (fr + rr), 1.64);
        let at = V3 { y: 0.25 * (fl + fr + rl + rr), ..at };
        let sort = (((b * 7.0).fract() * 3.0) as u32).min(2);
        Parked { at: at.to_f32(), heading: heading as f32, pitch: pitch as f32, bank: bank as f32, tint: paint(a, b), sort: sort + if a > 0.30 { 4 } else { 0 } }
    }

    pub(super) fn on_road(&mut self, foot: f64, pitch: f64, bank: f64) {
        self.at[1] = (foot - 0.05) as f32; // Road height already includes the paving lift.
        self.pitch = pitch as f32;
        self.bank = bank as f32;
    }

    /// Mark a driveway car: always snowed on bonnet and roof in winter, in quiet colours.
    pub(super) fn driveway(&mut self) {
        self.sort |= 4 | 8;
        // Shift bright/red tints to quiet winter navy/slate.
        if self.tint[0] > 0.20 && self.tint[1] < 0.08 {
            self.tint = [0.055, 0.10, 0.20];
        }
    }

    pub(super) fn is_driveway(&self) -> bool {
        (self.sort & 8) != 0
    }

    pub(super) fn pose(&self) -> ([f64; 2], f64, f64) {
        ([f64::from(self.at[0]), f64::from(self.at[2])], f64::from(self.heading), f64::from(self.at[1]))
    }

    fn away(&self, eye: V3) -> f64 {
        let (x, z) = (f64::from(self.at[0]) - eye.x, f64::from(self.at[2]) - eye.z);
        x * x + z * z
    }

    /// The car and the snow on it. A model's middle is under its back axle, but the boxes are measured from their own.
    fn bodies(&self, winter: bool) -> [Option<Body>; 2] {
        let turn = Quat::from_heading_pitch_bank(self.heading.into(), self.pitch.into(), self.bank.into());
        let [x, y, z] = self.at.map(f64::from);
        let shape = [Shape::Car, Shape::Wagon, Shape::Pickup][(self.sort & 3) as usize];
        let centre = Body { shape, at: v3(x,y+0.05,z), turn, scale: 1., tint: self.tint, pose: [0.;4], vel: V3::ZERO };
        let (car,snow) = parked_pair(centre);
        [Some(car), (winter && (self.sort & 4) != 0).then_some(snow)]
    }
}

/// Move from the parking space centre to the model's back axle, including its matching cap of snow.
pub fn parked_pair(mut car: Body) -> (Body,Body) {
    let (snow,back) = match car.shape {
        Shape::Car => (Shape::CarSnow,1.27),
        Shape::Wagon => (Shape::WagonSnow,1.27),
        _ => (Shape::PickupSnow,1.60),
    };
    if car.shape == Shape::Pickup { car.scale = 0.88; }
    car.at -= car.turn.forward()*(back*f64::from(car.scale));
    (car,Body { shape: snow, ..car })
}

/// The nearest of them as cars, and within how many metres of the eye there is no box left.
pub(super) fn nearest(all: &[Parked], taken: &[[f64;2]], eye: V3, [range, most]: [f64; 2], winter: bool, out: &mut Vec<Body>) -> f64 {
    out.clear();
    let mut near: Vec<(f64, &Parked)> = all
        .iter()
        .filter(|p| !p.is_driveway())
        .map(|p| (p.away(eye), p))
        .filter(|(d, _)| *d < (range + 1.0) * (range + 1.0))
        .collect();
    near.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    let near: Vec<(f64, &Parked)> = near.into_iter().map(|(d, p)| (d.sqrt(), p)).collect();
    // The shader has a car's place to a sixteenth of a metre only. End where there is a gap, so that none is there twice or not
    // at all.
    let mut count = near.iter().filter(|(d, _)| *d < range).count().min(most as usize);
    while count > 0 && near.get(count).is_some_and(|next| next.0 - near[count - 1].0 < 0.25) {
        count -= 1;
    }
    // Keep the distance cut unchanged so neither pane reveals a duplicate at the boundary.
    out.extend(near[..count].iter().filter(|(_,p)| !taken.iter().any(|&[x,z]|
        p.away(v3(x,0.,z))<0.01)).flat_map(|(_, p)| p.bodies(winter)).flatten());
    // Driveway cars are purely instanced (no distant building boxes) and disappear by 180–260 m.
    let drive_range = if most <= 16.0 { 180.0 } else { 260.0 };
    let drive_most = if most <= 16.0 { 12usize } else { 24usize };
    let mut drives: Vec<(f64, &Parked)> = all
        .iter()
        .filter(|p| p.is_driveway())
        .map(|p| (p.away(eye), p))
        .filter(|(d, _)| *d < drive_range * drive_range)
        .collect();
    drives.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    out.extend(drives.into_iter().take(drive_most).filter(|(_, p)| !taken.iter().any(|&[x, z]|
        p.away(v3(x, 0., z)) < 0.01)).flat_map(|(_, p)| p.bodies(winter)).flatten());
    match (count, near.get(count)) {
        (0, _) => 0.0,
        (n, Some(next)) => 0.5 * (near[n - 1].0 + next.0),
        _ => range + 0.5,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn car(x: f32, sort: u32) -> Parked {
        Parked { at: [x, 10.0, 0.0], heading: 0.0, pitch: 0.0, bank: 0.0, tint: [0.2; 3], sort }
    }

    #[test]
    fn each_car_is_a_model_or_two_boxes_and_never_both() {
        let all: Vec<Parked> = (0..60).map(|k| car(3.0 + 2.75 * k as f32, k % 3 + 4)).collect();
        let mut out = Vec::new();
        for (range, most) in [(40.0, 60.0), (70.0, 12.0), (2.0, 9.0)] {
            for step in 0..200 {
                let eye = v3(f64::from(step) * 0.37, 12.0, f64::from(step) * 0.11);
                let within = nearest(&all,&[], eye, [range, most], true, &mut out);
                let models = out.iter().filter(|b| matches!(b.shape, Shape::Car | Shape::Wagon | Shape::Pickup)).count();
                let hidden = all.iter().filter(|p| p.away(eye).sqrt() < within).count();
                assert_eq!(models, hidden, "at {step} within {within}");
                assert!(models as f64 <= most);
                // Nobody's place is so near the edge that a rounded one falls on the other side.
                assert!(all.iter().all(|p| (p.away(eye).sqrt() - within).abs() > 0.1));
            }
        }
    }

    #[test]
    fn a_taken_car_and_its_snow_leave_both_views() {
        let mut out = Vec::new();
        for x in [-8.,8.] {
            nearest(&[car(1.,4)],&[[1.,0.]],v3(x,0.,0.),[40.,9.],true,&mut out);
            assert!(out.is_empty());
        }
    }

    #[test]
    fn snow_lies_only_on_what_has_stood_there_in_winter() {
        let mut out = Vec::new();
        let all = [car(5.0, 0), car(9.0, 4)];
        nearest(&all,&[], V3::ZERO, [40.0, 9.0], true, &mut out);
        assert_eq!(out.iter().filter(|b| b.shape == Shape::CarSnow).count(), 1);
        nearest(&all,&[], V3::ZERO, [40.0, 9.0], false, &mut out);
        assert_eq!(out.len(), 2);
    }

    #[test]
    fn a_car_leans_with_the_ground_under_it() {
        // Uphill ahead lifts the nose, and ground that is higher on the left lowers the right side.
        let p = Parked { pitch: 0.1, bank: 0.05, ..car(0.0, 0) };
        let [body, _] = p.bodies(false);
        let turn = body.unwrap().turn;
        assert!(turn.forward().y > 0.09 && turn.rotate(V3::RIGHT).y < -0.04);
    }
}
