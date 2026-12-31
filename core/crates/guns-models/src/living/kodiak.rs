//! Blender-authored parts travel with the executable. No runtime file access.
//! See tools/art/kodiak.py for the palette, split normals and axis convention.
use super::shape::{Corner, Solid};

pub(super) fn tail(s: &mut Solid) {
    unpack(s, include_bytes!("kodiak.mesh"));
}

/// Keep the actual rear faces at distance, dropping the bevels and
/// returns. Reindex once at model creation so even the stamped letters
/// and lamp fins stay in register without keeping unused vertices.
pub(super) fn distant_tail(s: &mut Solid) {
    use super::shape::Stuff;
    let mut full = Solid::default();
    tail(&mut full);
    let mut remap = vec![None; full.corners.len()];
    for tri in full.indices.as_chunks::<3>().0 {
        if !tri.iter().all(|&i| full.corners[i as usize].normal[..3] == [0,0,-127]) {
            continue;
        }
        for &index in tri {
            let i = index as usize;
            let mapped = remap[i].get_or_insert_with(|| {
                let mut face = full.corners[i];
                // The distant reverse light skips the close lens shader.
                if face.normal[3] == Stuff::ReverseLens as i8 {
                    face.normal[3] = Stuff::BackupLamp as i8;
                }
                let next = s.corners.len() as u32;
                s.corners.push(face);
                next
            });
            s.indices.push(*mapped);
        }
    }
}

pub(super) fn packed(bytes: &[u8]) -> Solid {
    let mut s = Solid::default();
    unpack(&mut s, bytes);
    s
}

fn unpack(s: &mut Solid, bytes: &[u8]) {
    let word = |b: &[u8]| u16::from_le_bytes([b[0], b[1]]) as usize;
    let (inks, data) = bytes[4..].split_at(word(bytes) * 5);
    let (vertices, triangles) = data.split_at(word(&bytes[2..]) * 10);
    let base = s.corners.len() as u32;
    for b in vertices.as_chunks::<10>().0 {
        let i = b[9] as usize * 5;
        let ink = &inks[i..i+5];
        let pos = |j: usize| f32::from(i16::from_le_bytes([b[j], b[j+1]])) / 2000.;
        s.corners.push(Corner {
            at: [pos(0), pos(2), pos(4)],
            normal: [b[6] as i8, b[7] as i8, b[8] as i8, ink[3] as i8],
            color: [ink[0], ink[1], ink[2], 255],
            pivot: [0.; 3],
            joint: [0, ink[4], 0, 255],
        });
    }
    assert_eq!(triangles.len() % 6, 0);
    s.indices.extend(triangles.as_chunks::<2>().0.iter().map(|b| base + word(b) as u32));
}

#[test]
fn baked_tail_fits_the_bed_and_keeps_both_stop_lamps() {
    use super::Stuff;
    let mut s = Solid::default();
    tail(&mut s);
    assert!(!s.indices.is_empty() && s.indices.iter().all(|&i| (i as usize) < s.corners.len()));
    let mut lamps = [false; 2];
    for v in s.corners {
        let [x,y,z] = v.at;
        assert!(x.abs() < 1.05 && (0.15..1.20).contains(&y) && (-3.22..-2.5).contains(&z));
        let n = v.normal[..3].iter().map(|&x| i32::from(x).pow(2)).sum::<i32>();
        assert!((15_800..16_500).contains(&n));
        if v.normal[3] == Stuff::TailLamp as i8 && v.normal[2] < -100 && x.abs() > 0.82 {
            lamps[usize::from(x > 0.)] = true;
        }
    }
    assert_eq!(lamps, [true; 2]);
}
