//! Export the game's actual rest pose, first-person lens and hard points for
//! tools/art/seats.py. This review data never goes in the app bundle.
use guns_app::{Plain, wheels::{Wheels, Which}};
use guns_core::{V3, v3};
use guns_render::{Quality, models::living::model_at};
use std::io::{BufWriter, Write};

fn xyz(v: V3) -> [f64; 3] { [v.x, v.z, v.y] }

fn main() -> std::io::Result<()> {
    let folder = std::path::PathBuf::from(std::env::args().nth(1).expect("output directory"));
    std::fs::create_dir_all(&folder)?;
    for which in [Which::Truck, Which::Rally, Which::Tourer, Which::Tug, Which::Coupe, Which::Buggy] {
        let mut w = Wheels::at(which, [0.0; 2], 0.0, &Plain);
        w.inside = true;
        let cam = w.camera_for(0, &Plain);
        let floor = w.car.floor();
        let local = |at| xyz(w.car.att.unrotate(at - floor));
        let eye = local(cam.eye);
        let forward = xyz(w.car.att.unrotate(cam.att.forward()));
        let make = which.make();
        for (tier, quality) in [("tv", Quality::TV), ("mac", Quality::MAC)] {
            let path = folder.join(format!("{}-{tier}.jsonl", which.id()));
            let mut out = BufWriter::new(std::fs::File::create(path)?);
            writeln!(out, "[{eye:?},{forward:?},{},{},{:?}]", cam.fov_y, cam.near, [make.front, make.back, make.track, make.radius])?;
            for b in w.bodies_for(0) {
                let solid = model_at(b.shape, quality.detail).near;
                let mut vertices = Vec::new();
                let mut colors = Vec::new();
                for c in solid.corners {
                    let [x, y, z] = c.at.map(f64::from);
                    vertices.push(local(b.at + b.turn.rotate(v3(x, y, z) * f64::from(b.scale))));
                    let t = f32::from(c.joint[1]) / 255.0;
                    colors.push([0, 1, 2].map(|i| {
                        let level = f32::from(c.color[i]) / 255.0;
                        level * level * (1.0 - t + t * b.tint[i])
                    }));
                }
                writeln!(out, "[\"{:?}\",{:?},{vertices:?},{colors:?},{:?}]", b.shape, local(b.at), solid.indices)?;
            }
            out.flush()?;
        }
    }
    Ok(())
}
