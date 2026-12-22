//! `guns bake MODELS OUT`: pack the textures of the aircraft for the graphics card. Built only with
//! `--features bake`, because the packer takes a minute to compile.
//!
//! Every `X_color.png` that has an `X_detail.png`, or shares its family's, becomes `X_color.astc`,
//! and the detail picture `X_detail.astc`, in the same folders under OUT.

use ctt_astcenc::{Context, Flags, Preset, Profile, Swizzle, bindings, config_init};
use guns_render::models::packed::{BLOCK, Level, size_of_blocks, write};
use guns_render::models::textures::{Picture, shrink_color, shrink_detail};
use std::path::{Path, PathBuf};

pub fn run(args: &[String]) {
    let [models, out] = args else {
        eprintln!("usage: guns bake MODELS OUT");
        std::process::exit(2);
    };
    let mut before = 0;
    let mut after = 0;
    for folder in ["f22", "flanker", "cockpit"] {
        let into = Path::new(out).join(folder);
        std::fs::create_dir_all(&into).expect("the output folder should be writable");
        for detail in files(&Path::new(models).join(folder), "_detail.png") {
            let family = name(&detail).trim_end_matches("_detail.png").to_owned();
            let levels = shrink_detail(read(&detail));
            let mut keep = |file: String, pictures: &[Picture], in_color| {
                let packed = pack(pictures, in_color);
                before += pictures.iter().map(|p| p.texels.len() * 4).sum::<usize>();
                after += packed.len();
                println!("{file}: {} KB", packed.len() / 1024);
                std::fs::write(into.join(file), packed).expect("the output should be writable");
            };
            for color in files(&Path::new(models).join(folder), "_color.png") {
                if name(&color).starts_with(&family) {
                    let pictures = shrink_color(read(&color), &levels).unwrap_or_else(|e| panic!("{}: {e}", color.display()));
                    keep(name(&color).replace(".png", ".astc"), &pictures, true);
                }
            }
            keep(format!("{family}_detail.astc"), &levels, false);
        }
    }
    println!("{} MB before, {} MB after", before >> 20, after >> 20);
}

fn files(folder: &Path, ending: &str) -> Vec<PathBuf> {
    let all = std::fs::read_dir(folder).unwrap_or_else(|e| panic!("{}: {e}", folder.display()));
    let mut found: Vec<_> = all.flatten().map(|f| f.path()).filter(|p| name(p).ends_with(ending)).collect();
    found.sort();
    found
}

fn name(path: &Path) -> &str {
    path.file_name().and_then(|n| n.to_str()).unwrap_or_default()
}

fn read(path: &Path) -> Picture {
    let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    Picture::read(&bytes).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// `in_color` is for base colour in the display's scale with roughness in alpha. The other kind holds
/// four numbers that have nothing to do with each other.
fn pack(pictures: &[Picture], in_color: bool) -> Vec<u8> {
    let profile = if in_color { Profile::LdrSrgb } else { Profile::Ldr };
    let mut config = config_init(profile, BLOCK, BLOCK, 1, Preset::Thorough, Flags::USE_DECODE_UNORM8).expect("a valid packing");
    if !in_color {
        // A wrong slope shows in every highlight. A slightly wrong shade in a crease does not.
        (config.cw_b_weight, config.cw_a_weight) = (0.4, 0.6);
    }
    let mut context = Context::new_parallel(&config).expect("room to pack in");
    let packed: Vec<Vec<u8>> = pictures
        .iter()
        .map(|p| {
            let mut texels = p.texels.clone();
            let mut slice = texels.as_mut_ptr().cast();
            let mut image = bindings::astcenc_image { dim_x: p.width, dim_y: p.height, dim_z: 1, data_type: bindings::astcenc_type_ASTCENC_TYPE_U8, data: &mut slice };
            let mut blocks = vec![0; size_of_blocks(p.width, p.height)];
            context.compress(&mut image, Swizzle::IDENTITY, &mut blocks).expect("the picture should pack");
            context.compress_reset().expect("the packer should be ready for another");
            blocks
        })
        .collect();
    let levels: Vec<_> = pictures.iter().zip(&packed).map(|(p, blocks)| Level { width: p.width, height: p.height, blocks }).collect();
    write(&levels)
}
