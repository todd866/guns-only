//! Model textures worked out in advance and left as they are: every size of the picture as plain
//! RGBA. For a browser, where shrinking a large picture between two frames would be seen.

use super::glb::{ModelError, fault};
use super::textures::{Picture, Size, shrink_color, shrink_detail};
use crate::gpu::Gpu;

const MAGIC: &[u8; 8] = b"GOFLAT01";
const HEADER: usize = 16;

pub fn is_flat(file: &[u8]) -> bool {
    file.starts_with(MAGIC)
}

/// The two pictures of one skin, each with its smaller sizes. Takes a good part of a second.
pub fn flatten(color: Picture, detail: Picture) -> Result<[Vec<u8>; 2], ModelError> {
    flatten_without(color, detail, 0)
}

/// The same without the largest sizes, for a machine with little memory.
pub fn flatten_without(color: Picture, detail: Picture, largest: usize) -> Result<[Vec<u8>; 2], ModelError> {
    let detail = shrink_detail(detail);
    let color = shrink_color(color, &detail)?;
    let from = largest.min(detail.len() - 1);
    Ok([write(&color[from..]), write(&detail[from..])])
}

fn write(levels: &[Picture]) -> Vec<u8> {
    let mut file = Vec::with_capacity(HEADER + levels.iter().map(|l| l.texels.len() * 4).sum::<usize>());
    file.extend(MAGIC);
    file.extend(levels[0].width.to_le_bytes());
    file.extend(levels[0].height.to_le_bytes());
    levels.iter().for_each(|l| file.extend(bytemuck::cast_slice::<_, u8>(&l.texels)));
    file
}

/// Every size, largest first.
fn read(file: &[u8]) -> Result<Vec<Size<'_>>, ModelError> {
    let Some((head, mut rest)) = file.split_at_checked(HEADER).filter(|(h, _)| is_flat(h)) else {
        return fault("not a flat picture");
    };
    let word = |at: usize| u32::from_le_bytes([head[at], head[at + 1], head[at + 2], head[at + 3]]);
    let (mut width, mut height) = (word(8), word(12));
    let mut levels = Vec::new();
    while !rest.is_empty() {
        let Some((texels, after)) = rest.split_at_checked(width as usize * height as usize * 4).filter(|(t, _)| !t.is_empty()) else {
            return fault("a flat picture that ends early");
        };
        levels.push((width, height, texels));
        (width, height, rest) = (width / 2, height / 2, after);
    }
    if levels.is_empty() { fault("a flat picture with nothing in it") } else { Ok(levels) }
}

/// Put it on the graphics card, leaving out its `skip` largest sizes.
pub fn upload(gpu: &Gpu, label: &str, file: &[u8], format: wgpu::TextureFormat, skip: usize) -> Result<wgpu::TextureView, ModelError> {
    let levels = read(file)?;
    Ok(super::textures::upload(gpu, label, &levels[skip.min(levels.len() - 1)..], format))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_written_is_read_back() {
        let plain = |texel| Picture { width: 8, height: 8, texels: vec![texel; 64] };
        let [color, detail] = flatten(plain([10, 20, 30, 128]), plain([128, 128, 255, 0])).unwrap();
        let levels = read(&color).unwrap();
        assert_eq!(levels.iter().map(|l| l.0).collect::<Vec<_>>(), [8, 4, 2, 1]);
        assert_eq!(levels[0].2[..4], [10, 20, 30, 128]);
        assert_eq!(read(&detail).unwrap().len(), 4);
        assert!(read(&color[..color.len() - 1]).is_err() && read(b"GOFLAT01").is_err());
    }
}
