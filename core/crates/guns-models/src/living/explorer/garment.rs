//! Decode tools/art/garment_code.py output at model creation. Only the
//! finished vertex and index buffers are needed while either explorer moves.
use super::super::shape::{cross, sub, unit};
use super::*;

const WINTER: &[u8] = include_bytes!("winter.gar");
type Point = [f32; 3];

fn basis(angle: f32) -> [f32; 25] {
    let (u, v) = angle.sin_cos();
    let mut out = [1.; 25];
    let (mut a, mut b) = (u, v);
    for pair in out[1..].as_chunks_mut::<2>().0 {
        *pair = [a, b];
        (a, b) = (a * v + b * u, b * v - a * u);
    }
    out
}

fn point(terms: &[u8], weights: &[f32; 25]) -> Point {
    let mut position = [0.; 3];
    for &[key, lo, hi] in terms.as_chunks::<3>().0 {
        let k = usize::from(key);
        position[k % 3] += weights[k / 3] * f32::from(i16::from_le_bytes([lo, hi]));
    }
    // The pattern uses eighths of a millimetre, with height last.
    let [x, z, y] = position;
    [x / 8000., y / 8000., z / 8000.]
}

pub(super) fn winter_shell(s: &mut Solid, detail: u32) {
    let cloth = [
        COAT,
        TRIM,
        NAVY,
        WOOL,
        ink([0.032, 0.099, 0.127], Stuff::Dull),
        ink([0.023, 0.025, 0.027], Stuff::Dull),
    ];
    let mut data = WINTER.strip_prefix(b"GAR1").expect("garment format");
    while !data.is_empty() {
        let (&[label, arm, sides, rows], rest) = data.split_first_chunk::<4>().unwrap();
        data = &rest[usize::from(label)..];
        s.moves(match arm as i8 {
            0 => Joint::Fixed,
            h @ (-1 | 1) => Joint::Arm {
                from: [f32::from(h) * 0.211, 1.40, 0.],
                right: h > 0,
            },
            _ => unreachable!("unknown sleeve"),
        });
        let n = usize::from(sides) + if detail > 0 { 2 } else { 0 };
        let table: Vec<_> = (0..n)
            .map(|i| basis(std::f32::consts::TAU * i as f32 / n as f32))
            .collect();
        let rows = usize::from(rows);
        let mut points = Vec::with_capacity(rows * n);
        let mut fabrics = Vec::with_capacity(rows);
        for _ in 0..rows {
            let (&[fabric, count], rest) = data.split_first_chunk::<2>().unwrap();
            let (terms, next) = rest.split_at(3 * usize::from(count));
            data = next;
            points.extend(table.iter().map(|weights| point(terms, weights)));
            fabrics.push(fabric);
        }
        // Around the seam and across colour changes, share the same tangent
        // plane. Only duplicate a row where the cloth really changes.
        let mut last = 0;
        for row in 0..rows - 1 {
            let paint = &cloth[usize::from(fabrics[row])];
            let first = if row == 0 || fabrics[row] != fabrics[row - 1] {
                row
            } else {
                row + 1
            };
            for j in first..=row + 1 {
                last = s.corners.len() as u32;
                for i in 0..n {
                    let ring = &points[j * n..][..n];
                    let around = sub(ring[(i + 1) % n], ring[(i + n - 1) % n]);
                    let along = sub(
                        points[(j + 1).min(rows - 1) * n + i],
                        points[j.saturating_sub(1) * n + i],
                    );
                    s.corner(ring[i], unit(cross(around, along)), paint, Joint::Fixed);
                }
            }
            let count = n as u32;
            for i in 0..count {
                let a = last + i;
                let b = last + (i + 1) % count;
                s.indices.extend([a - count, b - count, b, a - count, b, a]);
            }
        }
        let inside = points[(rows / 2) * n];
        points[..n].reverse();
        s.face(&points[..n], inside, &cloth[usize::from(fabrics[0])]);
        s.face(
            &points[(rows - 1) * n..],
            inside,
            &cloth[usize::from(fabrics[rows - 1])],
        );
    }
    s.moves(Joint::Fixed);
}

#[test]
fn tv_sections_match_the_original_blender_fit() {
    let mut shell = Solid::default();
    winter_shell(&mut shell, 0);
    let source = include_bytes!("../explorer.mesh");
    let count = usize::from(u16::from_le_bytes([source[0], source[1]]));
    let (vertices, indices) = source[2..].split_at(count * 11);
    assert_eq!(shell.indices.len() * 2, indices.len());
    // The reference duplicates seams. Compare by position and sleeve instead
    // of relying on a particular exporter triangle order.
    for v in vertices.as_chunks::<11>().0 {
        let p = [0, 2, 4].map(|i| f32::from(i16::from_le_bytes([v[i], v[i + 1]])) / 2000.);
        let joint = match v[10] as i8 {
            1 => 5,
            -1 => 6,
            _ => 0,
        };
        assert!(
            shell.corners.iter().any(|c| c.joint[0] == joint
                && sub(c.at, p).iter().map(|v| v * v).sum::<f32>() < 0.002 * 0.002),
            "missing point {p:?}"
        );
    }
}
