//! The Swift's circuit card and embossed headrest. Use an unused patch of
//! its existing atlas, so the marks receive cockpit lighting and shadows.
use crate::{gpu::Gpu, lettering};
use guns_core::frame::swift_card::{DOWNWIND_NM,MAX_BANK_DEG,PULL_UP_KT};
use crate::models::{ModelError, textures::{Picture,shrink_color,shrink_detail}};

const W: usize = 512;

fn label(pixels: &mut [[u8;4]], words: &str, x: usize, y: usize, height: f32, ink: [u8;4]) {
    let radius = height*0.075;
    lettering::write(words,false,|a,b| {
        let dx = (b[0]-a[0])*height;
        let dy = (a[1]-b[1])*height;
        let steps = dx.abs().max(dy.abs()).ceil().max(1.) as usize;
        for k in 0..=steps {
            let f = k as f32/steps as f32;
            let px = x as f32+a[0]*height+dx*f;
            let py = y as f32-a[1]*height+dy*f;
            for j in (py-radius) as usize..=(py+radius) as usize {
                for i in (px-radius) as usize..=(px+radius) as usize {
                    if (i as f32-px).powi(2)+(j as f32-py).powi(2)<=radius*radius {
                        pixels[j*W+i] = ink;
                    }
                }
            }
        }
    });
}

fn atlas() -> (Picture,Picture) {
    let mut paint = vec![[32,35,37,183];W*W];
    let mut relief = vec![[128,128,242,0];W*W];
    let ink = [217,216,198,174];
    let yellow = [233,182,68,165];
    for row in 68..75 { paint[row*W+24..row*W+488].fill(yellow); }
    label(&mut paint,"SWIFT   /   CIRCUIT",31,51,22.,yellow);
    let [low,high] = DOWNWIND_NM;
    let rows = [("PULL UP",format!("{PULL_UP_KT:.0} KT")),("DOWNWIND",format!("{low:.1}-{high:.1} NM")),
                ("BASE BANK",format!("{MAX_BANK_DEG:.0} MAX"))];
    for (i,(left,right)) in rows.iter().enumerate() {
        let y = 118+51*i;
        label(&mut paint,left,32,y,22.,ink);
        label(&mut paint,right,480-(lettering::width(right)*22.) as usize,y,22.,ink);
    }
    // The pad has a pebbled surface. Break up its specular lobe, not just the albedo.
    for i in W*256..W*W {
        let hash = (i as u32).wrapping_mul(2654435761);
        let bits = hash.wrapping_mul(hash ^ (hash>>16)).to_le_bytes();
        let grain = bits[0]%8;
        paint[i] = [24+grain,26+grain,25+grain,130+bits[1]%68];
        relief[i] = [116+bits[2]%25,116+bits[3]%25,235,0];
    }
    label(&mut paint,"SWIFT",175,351,33.,[72,76,70,195]);
    let picture = |texels| Picture { width:512,height:512,texels };
    (picture(paint),picture(relief))
}

pub fn stamp(gpu: &Gpu, color: &wgpu::TextureView, detail: &wgpu::TextureView) -> Result<(),ModelError> {
    let (paint,relief) = atlas();
    let bumps = shrink_detail(relief);
    let ink = shrink_color(paint,&bumps)?;
    for (texture,levels) in [(color.texture(),ink),(detail.texture(),bumps)] {
        if !matches!(texture.format(),wgpu::TextureFormat::Rgba8Unorm|wgpu::TextureFormat::Rgba8UnormSrgb) { continue; }
        for mip in 0..texture.mip_level_count() {
            if texture.width()!=texture.height() { break; }
            let width = texture.width()>>mip;
            if width<16 { break; }
            let Some(p) = levels.iter().find(|p| p.width==width/4) else { continue };
            let origin = wgpu::Origin3d { x:0,y:width/2,z:0 };
            gpu.queue.write_texture(wgpu::TexelCopyTextureInfo { mip_level:mip,origin,..texture.as_image_copy() },
                bytemuck::cast_slice(&p.texels),
                wgpu::TexelCopyBufferLayout { offset:0,bytes_per_row:Some(4*p.width),rows_per_image:None },
                wgpu::Extent3d { width:p.width,height:p.height,depth_or_array_layers:1 });
        }
    }
    Ok(())
}
