//! A small circular skyline at window height, shared by the panels of one car.
//! Angles start at north and run east. Store sine of elevation for direct use with unit rays.
use super::{Land, plants::SQUARE};
use guns_core::{V3, v3};
use guns_world::towns::{Build, Building};

const WALLS: usize = 8;

// A wall faces the anchor car. Store its bottom centre relative to this
// pane's eye, half span, outward normal in XZ, height and visibility
// (negative for glass).
#[repr(C)]
#[derive(Default, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Wall {
    centre: [f32;4],
    face: [f32;4],
}

#[derive(Default)]
struct Fronts {
    walls: [Wall;WALLS],
    score: [f64;WALLS],
    omitted: f64,
}

impl Fronts {
    fn add(&mut self, base: V3, b: &Building, kind: u8, at: V3, eye: V3) {
        if b.height < 2.5 { return; }
        let (s,c) = f64::from(b.heading).sin_cos();
        let long = v3(s,0.,c);
        let right = v3(c,0.,-s);
        for (axis,depth,span) in [(long,b.length,b.width),(right,b.width,b.length)] {
            let facing = (at-base).dot(axis);
            let gap = facing.abs()-f64::from(depth)*0.5;
            if gap <= 0. || gap >= 125. { continue; }
            let normal = axis * facing.signum();
            let centre = base + normal * (f64::from(depth)*0.5);
            let half = f64::from(span)*0.5;
            let side = ((at-centre).dot(V3::UP.cross(normal)).abs()-half).max(0.);
            let up = (base.y-at.y).max(at.y-base.y-f64::from(b.height)).max(0.);
            let d = (gap*gap + side*side + up*up).sqrt();
            // Rank by projected area, discounting grazing views. A short
            // shop beside the driver can cover more glass than a tower.
            let score = (half/d).min(1.) * (f64::from(b.height)/d).min(1.) * gap/d * (1.-d/125.);
            self.omitted = self.omitted.max(score.min(self.score[WALLS-1]));
            if score <= self.score[WALLS-1] { continue; }
            let i = self.score.partition_point(|&v| v >= score);
            self.score[i..].rotate_right(1);
            self.walls[i..].rotate_right(1);
            self.score[i] = score;
            let [x,y,z] = (centre-eye).to_f32();
            self.walls[i] = Wall { centre:[x,y,z,span*0.5], face:[normal.x as f32,normal.z as f32,b.height,if matches!(kind,27 | 28) { -1. } else { 1. }] };
        }
    }

    // Fade before the first excluded face overtakes a selected one.
    fn finish(mut self) -> [Wall;WALLS] {
        for (wall,score) in self.walls.iter_mut().zip(self.score) {
            let blend = ((score-self.omitted)/(0.16*score+0.001)).clamp(0.,1.);
            wall.face[3] *= (blend*blend*(3.-2.*blend)) as f32;
        }
        self.walls
    }
}

type Strip = [[f32; 4]; 256];

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct Skyline {
    bins: Strip,
    // Project the snow line at the distances of the winning ridge and
    // shoulder probes. Keep one row per measured azimuth, before infill.
    snow: [[f32; 4]; 64],
    walls: [Wall; WALLS],
    paint: [f32;4],
    receiver: [f32;4],
}
const STEP: f32 = std::f32::consts::TAU / 256.;

fn elevation(r: f32, y: f32) -> f32 {
    y / (r * r + y * y).sqrt()
}

fn crown(strip: &mut Strip, [x,y,z]: [f32;3], tall: f32, tint: [u8;4]) {
    let r2 = x*x + z*z;
    if tall < 2. || !(1.0..14400.).contains(&r2) || y + tall < 0. { return; }
    let r = r2.sqrt();
    let center = x.atan2(z) / STEP;
    let width = ((0.19 * tall / r).atan() / STEP).max(0.75);
    let fade = ((120. - r) / 36.).min(1.);
    for i in (center - width).ceil() as i32..=(center + width).floor() as i32 {
        let u = (i as f32 - center).abs() / width;
        let top = elevation(r, y + tall * (1. - 0.68 * u)) * fade;
        let bin = &mut strip[(i & 255) as usize];
        if top > bin[1] {
            bin[1] = top;
            bin[2] = (f32::from(tint[0]) - f32::from(tint[1])) / 100.;
        }
    }
}

impl Skyline {
    pub(crate) fn wall_count(&self) -> usize {
        self.walls.iter().take_while(|w| w.centre[3] > 0.).count()
    }
}

impl Land {
    pub(crate) fn skyline(&self, mut at: V3, eye: V3) -> Option<(Skyline, &wgpu::TextureView)> {
        let l = self.loaded.as_ref()?;
        at.y += 1.1;
        let mut strip = [[0.; 4]; 256];
        let mut snow = [[0.; 4]; 64];
        let line = self.season.snow_line - at.y as f32;
        for i in (0..256).step_by(4) {
            let (x,z) = (f64::from(i as f32 * STEP)).sin_cos();
            // Save the nearer shoulder separately for atmospheric perspective.
            // Reuse the height probes and the unused fourth component.
            let mut ridge = -1_f32;
            let mut limit = 1.;
            let band = &mut snow[i/4];
            band[2] = self.season.autumn;
            band[3] = self.season.winter;
            for r in [45., 110., 260., 620., 1500., 3600., 8500.] {
                let h = l.ground.height(at.x + x*r, at.z + z*r) - at.y;
                let rise = elevation(r as f32, h as f32);
                if rise > ridge {
                    ridge = rise;
                    limit = elevation(r as f32, line);
                }
                if r == 260. {
                    strip[i][3] = ridge;
                    band[1] = limit;
                }
            }
            strip[i][0] = ridge;
            band[0] = limit;
        }
        for i in (0..256).step_by(4) {
            for channel in [0,3] {
                let slope = (strip[(i + 4) & 255][channel] - strip[i][channel]) * 0.25;
                for j in 1..4 { strip[i+j][channel] = strip[i][channel] + slope * j as f32; }
            }
        }
        for square in l.plants.squares() {
            let d = square.corner - at;
            if d.x > 120. || d.z > 120. || d.x < -SQUARE - 120. || d.z < -SQUARE - 120. { continue; }
            let [x,y,z] = d.to_f32();
            for tree in &square.placed {
                let [a,b,c] = tree.at;
                crown(&mut strip, [x+a,y+b,z+c], tree.tall, tree.tint);
            }
        }
        let mut fronts = Fronts::default();
        if let Some(built) = &l.built {
            let coast = *l.ground.map() == guns_world::maps::PACIFIC;
            for b in built.what.towns.near([at.x,at.z],160.) {
                match b.build {
                    Build::Trailer if coast => super::towns::coast_part(&l.ground,b,
                        &mut |base,part,kind| fronts.add(base,&part,kind,at,eye)),
                    Build::House | Build::Block | Build::Tower | Build::Shed | Build::Hangar => {
                        let floor = if b.build == Build::House { b.top(&l.ground)-b.height as f64 }
                            else { super::towns::foot(&l.ground,b) };
                        let base = v3(b.at[0] as f64,floor,b.at[1] as f64);
                        fronts.add(base,b,b.build as u8,at,eye);
                    }
                    _ => {}
                }
            }
        }
        let middle = l.paint.centre()?;
        let scale = (0.5 / super::paint::HALF) as f32;
        let strength = if *l.ground.map() == guns_world::maps::PACIFIC { 0.72 } else { 1. };
        let paint = [(middle.x-eye.x) as f32,(middle.z-eye.z) as f32,scale,strength];
        let floor = v3(at.x,l.ground.height(at.x,at.z),at.z);
        let receiver = receiver_plane(floor,l.ground.normal(at.x,at.z),eye);
        Some((Skyline { bins: strip, snow, walls: fronts.finish(), paint, receiver }, &l.paint.view))
    }
}

// Signed distance to the tangent plane at the car, in camera coordinates.
// Subtract the eye in f64 before packing, even far from the world origin.
fn receiver_plane(floor: V3, normal: V3, eye: V3) -> [f32;4] {
    let [x,y,z] = normal.to_f32();
    [x,y,z,(eye-floor).dot(normal) as f32]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projected_snow_follows_the_range_and_fits_the_uniform() {
        assert_eq!(size_of::<Skyline>(), (256+64)*16 + WALLS*32 + 32);
        assert_eq!(std::mem::offset_of!(Skyline,snow), 256*16);
        for range in [45.,260.,8500.] {
            for line in [-200.,0.,900.] {
                let boundary = elevation(range,line);
                assert!(elevation(range,line-5.) < boundary);
                assert!(elevation(range,line+5.) > boundary);
            }
        }
    }

    #[test]
    fn reflected_walls_follow_the_eye_and_keep_the_nearest_fronts() {
        let b = Building { at:[0.;2], heading:0., length:8., width:14., height:10., build:Build::Block };
        let mut fronts = Fronts::default();
        let anchor = v3(51500.,920.,-23944.);
        let eye = anchor + v3(2.,3.,-6.);
        for i in (1..=14).rev() {
            fronts.add(anchor + v3(0.,0.,10.*i as f64),&b,1,anchor,eye);
        }
        assert_eq!(fronts.walls[0].centre,[-2.,-3.,12.,7.]);
        assert_eq!(fronts.walls[0].face,[0.,-1.,10.,1.]);
        assert_eq!(fronts.walls[7].centre[2],82.);
        // Two equally ranked candidates at the limit have no hard pop.
        fronts.add(anchor + v3(0.,0.,80.),&b,1,anchor,eye);
        let walls = fronts.finish();
        assert_eq!(walls[7].face[3],0.);
        assert_eq!(walls[0].face[3],1.);
        let mut other = Fronts::default();
        other.add(anchor,&b,1,anchor+V3::RIGHT*12.,anchor);
        assert_eq!(other.walls[0].centre,[7.,0.,0.,4.]);
        assert_eq!(other.walls[0].face,[1.,0.,10.,1.]);
        assert_eq!(other.walls[1].centre,[0.;4]);
    }

    #[test]
    fn a_panel_and_its_shadow_share_the_same_slope_in_both_cameras() {
        let floor = v3(51596.,917.,-23982.);
        let normal = v3(0.,0.8,-0.6);
        let sun = v3(0.6,0.8,0.);
        for eye in [floor+v3(4.,2.,-6.),floor+v3(-36.,4.,12.)] {
            let [x,y,z,w] = receiver_plane(floor,normal,eye);
            let n = v3(x.into(),y.into(),z.into());
            let panel = floor-eye+V3::UP*2.;
            let t = (n.dot(panel)+f64::from(w))/n.dot(sun);
            let shadow = panel-sun*t;
            assert!((shadow+eye-floor-v3(-1.5,0.,0.)).length() < 1e-5);
        }
    }

    #[test]
    fn trees_wrap_at_north_and_keep_the_highest_crown() {
        let mut strip = [[0.; 4]; 256];
        crown(&mut strip, [0.,-1.,10.], 11., [150,80,0,0]);
        assert!((strip[0][1] - 0.5_f32.sqrt()).abs() < 0.001);
        assert_eq!(strip[255], strip[1]);
        assert!(strip[255][1] > 0. && strip[255][1] < strip[0][1]);
        let before = strip;
        crown(&mut strip, [0.,-1.,10.], 7., [0;4]);
        crown(&mut strip, [130.,0.,0.], 24., [0;4]);
        assert_eq!(strip, before);
        crown(&mut strip, [10.,-1.,0.], 11., [0;4]);
        assert_eq!(strip[64][1], strip[0][1]);
        assert_eq!(strip[192][1], 0.);
    }
}
