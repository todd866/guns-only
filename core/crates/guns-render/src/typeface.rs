//! The typeface of everything that is not an instrument: one atlas of signed distances and the tables that set
//! type with it, read from `assets/lettering/overpass.bin`, which `tools/lettering/bake.py` makes. See there for
//! the file. The apps and the tools have the file built into them, as they have the smallest of their pictures;
//! the web page has it as a file of its own and hands it over with [`install`]. Until then, and if it is
//! damaged, there is none and the line lettering of [`crate::lettering`] is drawn instead.

use std::sync::OnceLock;

/// Where the file is, by its place in the assets folder.
pub const FILE: &str = "lettering/overpass.bin";

/// A 1024th of an em: every measure here is in these, so that a letter 200 pixels tall is set to a quarter of a pixel.
pub const UNIT: f32 = 1024.0;

/// How far a space carries the pen, in 1/1024 em. The file has no letter for it.
pub(crate) const SPACE: f32 = 256.0;

/// One letter: its cell in the atlas, and where the cell stands beside the origin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glyph {
    pub code: u16,
    pub x: u16,
    pub y: u16,
    pub wide: u8,
    pub high: u8,
    /// From the origin to the left of the cell.
    pub left: i16,
    /// From the bottom of the cell up to the line.
    pub foot: i16,
    pub advance: u16,
}

/// An accented letter: a letter and a mark, and where the mark's origin stands beside the letter's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub code: u16,
    pub letter: u8,
    pub mark: u8,
    pub right: i16,
    pub up: i16,
}

/// Where a letter is set: its glyph, and its origin from the left of the line and the top of a capital,
/// both in 1/1024 em.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub glyph: u8,
    pub x: f32,
    pub y: f32,
}

pub struct Face {
    /// The size the letters were drawn at, in texels.
    pub em: u16,
    /// How far from its edge a texel clamps, in texels.
    pub spread: f32,
    /// Height of a capital.
    pub cap: u16,
    pub glyphs: Vec<Glyph>,
    /// The glyphs by their code, least first.
    order: Vec<u8>,
    kern: Vec<(u16, u16, i8)>,
    marks: Vec<Mark>,
    pub atlas: (u16, u16),
    /// The atlas itself, a byte a texel, row after row from the top: 128 at the edge of the letter, 1 far inside, 255 far outside.
    pub bytes: Vec<u8>,
}

impl Face {
    /// Everything in the file. `None` if it is not whole.
    pub fn read(bytes: &[u8]) -> Option<Face> {
        let u16at = |at: usize| Some(u16::from_le_bytes([*bytes.get(at)?, *bytes.get(at + 1)?]));
        if bytes.len() < 24 || bytes.get(..4)? != b"GOTF" || bytes[4] != 2 {
            return None;
        }
        let (em, spread, faces) = (bytes[5], bytes[6], bytes[7]);
        let (cap, glyphs, pairs, marks, wide, high) = (u16at(8)?, u16at(10)?, u16at(12)?, u16at(14)?, u16at(16)?, u16at(18)?);
        let size = u16at(20)? as u32 | (u16at(22)? as u32) << 16;
        if em == 0 || spread == 0 || faces != 1 || cap == 0 || glyphs == 0 || glyphs > 255 || wide == 0 || high == 0 {
            return None;
        }
        if size != wide as u32 * high as u32 {
            return None;
        }
        let mut at = 24;
        let mut table = Vec::with_capacity(glyphs as usize);
        for _ in 0..glyphs {
            let g = Glyph {
                code: u16at(at)?,
                x: u16at(at + 2)?,
                y: u16at(at + 4)?,
                wide: *bytes.get(at + 6)?,
                high: *bytes.get(at + 7)?,
                left: u16at(at + 8)? as i16,
                foot: u16at(at + 10)? as i16,
                advance: u16at(at + 12)?,
            };
            if table.iter().any(|other: &Glyph| other.code == g.code) || g.wide == 0 || g.high == 0 {
                return None;
            }
            let (far, down) = (g.x as u32 + g.wide as u32, g.y as u32 + g.high as u32);
            if far > wide as u32 || down > high as u32 {
                return None;
            }
            table.push(g);
            at += 14;
        }
        let mut order: Vec<u8> = (0..table.len() as u8).collect();
        order.sort_by_key(|&i| table[i as usize].code);
        let known = |i: u8| (i as usize) < table.len();
        let mut kern = Vec::with_capacity(pairs as usize);
        for _ in 0..pairs {
            let (a, b, by) = (*bytes.get(at)?, *bytes.get(at + 1)?, *bytes.get(at + 2)? as i8);
            if !known(a) || !known(b) {
                return None;
            }
            kern.push((a as u16, b as u16, by));
            at += 3;
        }
        kern.sort();
        let mut accents = Vec::with_capacity(marks as usize);
        for _ in 0..marks {
            let m = Mark { code: u16at(at)?, letter: *bytes.get(at + 2)?, mark: *bytes.get(at + 3)?, right: u16at(at + 4)? as i16, up: u16at(at + 6)? as i16 };
            if !known(m.letter) || !known(m.mark) {
                return None;
            }
            accents.push(m);
            at += 8;
        }
        Some(Face {
            em: em as u16,
            spread: spread as f32 / 16.0,
            cap,
            glyphs: table,
            order,
            kern,
            marks: accents,
            atlas: (wide, high),
            bytes: bytes.get(at..at + size as usize)?.to_vec(),
        })
    }

    pub fn glyph(&self, letter: char) -> Option<u8> {
        self.order.binary_search_by(|&i| self.glyphs[i as usize].code.cmp(&(letter as u32 as u16))).ok().map(|i| self.order[i])
    }

    pub(crate) fn mark(&self, letter: char) -> Option<&Mark> {
        let code = letter as u32 as u16;
        self.marks.iter().find(|m| m.code == code)
    }

    /// How much less the pen carries from `a` to `b`, in 1/1024 em.
    fn kern(&self, a: u8, b: u8) -> f32 {
        self.kern.binary_search_by(|k| (k.0, k.1).cmp(&(a as u16, b as u16))).map_or(0.0, |i| self.kern[i].2 as f32)
    }

    /// Whether anything is drawn for this letter.
    pub fn draws(&self, letter: char) -> bool {
        self.glyph(letter).is_some() || self.mark(letter).is_some()
    }

    /// Set a line: every letter with its origin, and how wide the line is, all in 1/1024 em. The line starts at
    /// the ink of its first letter and ends at the ink of its last; its capitals are `cap` tall from `y` 0, and a
    /// mark stands above them. A letter the file does not have carries the pen half an em and draws nothing.
    pub fn set(&self, text: &str) -> (Vec<Placed>, f32) {
        let mut placed = Vec::new();
        let (lo, hi) = self.walk(text, |glyph, x, y| placed.push(Placed { glyph, x, y }));
        for p in &mut placed {
            p.x -= lo;
        }
        (placed, hi - lo)
    }

    /// How wide the line is, in 1/1024 em, as [`Face::set`] says.
    pub fn wide(&self, text: &str) -> f32 {
        let (lo, hi) = self.walk(text, |_, _, _| {});
        hi - lo
    }

    /// Call `each` for every glyph of the line at its origin, and say where the ink starts and ends. The origins
    /// come out from where the pen began.
    fn walk(&self, text: &str, mut each: impl FnMut(u8, f32, f32)) -> (f32, f32) {
        let (mut pen, mut last): (f32, Option<u8>) = (0.0, None);
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        let reach = self.spread * UNIT / self.em as f32;
        let mut put = |glyph: u8, x: f32, y: f32| {
            let g = &self.glyphs[glyph as usize];
            lo = lo.min(x + g.left as f32 + reach);
            // The cell is `wide` texels over, and its first `spread` are outside the ink.
            hi = hi.max(x + g.left as f32 + g.wide as f32 * UNIT / self.em as f32 - reach);
            each(glyph, x, y);
        };
        for letter in text.chars() {
            if let Some(m) = self.mark(letter) {
                if let Some(p) = last {
                    pen += self.kern(p, m.letter);
                }
                put(m.letter, pen, self.cap as f32);
                put(m.mark, pen + m.right as f32, self.cap as f32 - m.up as f32);
                pen += self.glyphs[m.letter as usize].advance as f32;
                last = Some(m.letter);
            } else if let Some(g) = self.glyph(letter) {
                if let Some(p) = last {
                    pen += self.kern(p, g);
                }
                put(g, pen, self.cap as f32);
                pen += self.glyphs[g as usize].advance as f32;
                last = Some(g);
            } else {
                pen += if letter == ' ' { SPACE } else { UNIT * 0.5 };
            }
        }
        if lo > hi { (0.0, 0.0) } else { (lo, hi) }
    }
}

impl Face {
    /// How much of a pixel of the screen the letter `glyph` covers at (`x`, `y`), which are pixels of the screen
    /// from the top left of its cell. The same sum as the shader makes: the atlas read between its texels, as a
    /// distance in texels, by the texel's size in pixels, and covered where it is less than half a pixel outside.
    /// So the edge is one pixel over, in linear light, and nothing else is added to it.
    pub fn cover(&self, glyph: u8, x: f32, y: f32, texel: f32) -> f32 {
        let g = &self.glyphs[glyph as usize];
        let (u, v) = (x / texel - 0.5, y / texel - 0.5);
        let (i, j) = (u.floor(), v.floor());
        let (fu, fv) = (u - i, v - j);
        let value = |i: f32, j: f32| {
            let (i, j) = (i.clamp(0.0, f32::from(g.wide - 1)) as usize, j.clamp(0.0, f32::from(g.high - 1)) as usize);
            f32::from(self.bytes[(g.y as usize + j) * self.atlas.0 as usize + g.x as usize + i])
        };
        let read = value(i, j) * (1.0 - fu) * (1.0 - fv) + value(i + 1.0, j) * fu * (1.0 - fv)
            + value(i, j + 1.0) * (1.0 - fu) * fv + value(i + 1.0, j + 1.0) * fu * fv;
        let far = (read - 128.0) / 127.0;
        (0.5 - far * self.spread * texel).clamp(0.0, 1.0)
    }
}

static FACE: OnceLock<Option<Face>> = OnceLock::new();

/// The file as the apps and the tools have it: built in with them.
#[cfg(not(target_arch = "wasm32"))]
const SHIPPED: &[u8] = include_bytes!("../../../assets/lettering/overpass.bin");

/// Keep this file as the typeface from now on, as a page does with the file it fetched. The first whole one
/// stays: a later call changes nothing.
pub fn install(bytes: &[u8]) -> bool {
    if FACE.get().is_some_and(|f| f.is_some()) {
        return true;
    }
    let _ = FACE.set(Face::read(bytes));
    FACE.get().is_some_and(|f| f.is_some())
}

/// The typeface: the file that was built in, or the one a page handed over. `None` when there is none whole, and
/// then the line lettering is drawn.
pub fn face() -> Option<&'static Face> {
    #[cfg(not(target_arch = "wasm32"))]
    { FACE.get_or_init(|| Face::read(SHIPPED)).as_ref() }
    #[cfg(target_arch = "wasm32")]
    { FACE.get().and_then(|f| f.as_ref()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE_BYTES: &[u8] = include_bytes!("../../../assets/lettering/overpass.bin");

    #[test]
    fn what_is_built_in_is_the_typeface() {
        assert!(Face::read(FILE_BYTES).is_some() && install(&FILE_BYTES[..100]));
        assert_eq!(face().map(|f| f.atlas), Some((592, 572)));
    }

    #[test]
    fn the_file_is_whole_and_under_its_budget() {
        let face = Face::read(FILE_BYTES).expect("the typeface as it was baked");
        assert!(FILE_BYTES.len() <= 450_000, "{} bytes", FILE_BYTES.len());
        assert_eq!((face.em, face.cap, face.atlas), (64, 736, (592, 572)));
        assert_eq!(face.bytes.len(), 592 * 572);
        for letter in ('A'..='Z').chain('a'..='z').chain('0'..='9').chain(".,:;-+/%()'\"!?©°".chars()) {
            assert!(face.draws(letter), "{letter}");
        }
        assert!(!face.draws(' '));
    }

    #[test]
    fn a_damaged_file_is_no_typeface() {
        let mut short = FILE_BYTES[..FILE_BYTES.len() - 1].to_vec();
        short[20..24].copy_from_slice(&1000u32.to_le_bytes());
        assert!(Face::read(&short).is_none());
        assert!(Face::read(&FILE_BYTES[..200]).is_none());
        let mut other = FILE_BYTES.to_vec();
        other[0] = b'X';
        assert!(Face::read(&other).is_none());
        let mut lost = FILE_BYTES.to_vec();
        lost.truncate(FILE_BYTES.len() - 1);
        assert!(Face::read(&lost).is_none());
    }

    #[test]
    fn every_capital_has_ink_and_the_kerning_pulls_av_together() {
        let face = Face::read(FILE_BYTES).unwrap();
        let wide = face.atlas.0;
        let at = |g: &Glyph, i: u32, j: u32| face.bytes[(g.y as u32 + j) as usize * wide as usize + (g.x as u32 + i) as usize];
        for letter in 'A'..='Z' {
            let g = face.glyphs[face.glyph(letter).unwrap() as usize];
            assert!((0..g.high as u32).flat_map(|j| (0..g.wide as u32).map(move |i| at(&g, i, j))).any(|t| t < 64), "{letter} is hollow");
        }
        assert!(face.wide("AV") < face.wide("AA") && face.wide("A V") > face.wide("AV"));
        assert!(face.wide("IIII") > face.wide("III") && face.wide("W") > face.wide("I") && face.wide("I") > 0.0);
    }

    #[test]
    fn a_line_is_set_from_its_first_ink_to_its_last_and_a_mark_stands_above() {
        let face = Face::read(FILE_BYTES).unwrap();
        assert_eq!(face.wide(""), 0.0);
        assert_eq!(face.set(""), (Vec::<Placed>::new(), 0.0));
        // A line is shifted so that its first ink is at 0.
        let (first, _) = face.set("To");
        let g = &face.glyphs[first[0].glyph as usize];
        assert!((first[0].x + g.left as f32 + face.spread * UNIT / face.em as f32).abs() < 1e-3);
        let (placed, _) = face.set("À");
        assert_eq!(placed.len(), 2);
        assert_eq!(placed[0].y, face.cap as f32);
        assert!(placed[1].y < placed[0].y);
        for line in ["Photographs for Dot", "FLY ABOUT: PYLONS 489 FT", "ÀÉÎÕ Üß Œuf ångström", "Hatcher Pass"] {
            let (placed, wide) = face.set(line);
            // Every letter is one glyph, and an accented letter a letter and its mark.
            assert_eq!(placed.len(), line.chars().filter(|c| face.draws(*c)).map(|c| 1 + usize::from(face.mark(c).is_some())).sum::<usize>());
            let g = |p: Placed| &face.glyphs[p.glyph as usize];
            let reach = face.spread * UNIT / face.em as f32;
            let left = placed.iter().map(|p| g(*p).left as f32 + p.x + reach).fold(f32::MAX, f32::min);
            let right = placed.iter().map(|p| g(*p).left as f32 + g(*p).wide as f32 * UNIT / face.em as f32 + p.x - reach).fold(f32::MIN, f32::max);
            assert!((right - left - wide).abs() < 1e-3, "{line}: {wide} against {}", right - left);
        }
    }

    /// What the card draws for the letter `letter`, whose capital is `pixels` tall, as a row of cover through it
    /// a fifth of the way down, where `H` is two stems and nothing else: a pixel each.
    fn through(letter: char, pixels: f32) -> Vec<f32> {
        let face = Face::read(FILE_BYTES).unwrap();
        let g = face.glyph(letter).unwrap();
        let glyph = &face.glyphs[g as usize];
        let texel = pixels / face.cap as f32 * UNIT / face.em as f32;
        let (wide, row) = (f32::from(glyph.wide) * texel, f32::from(glyph.high) * texel * 0.2);
        (0..wide.ceil() as usize).map(|i| face.cover(g, i as f32 + 0.5, row + 0.5, texel)).collect()
    }

    #[test]
    fn a_letter_is_sharp_from_9_pixels_to_200_on_every_display() {
        // A capital of 9 units is 9 pixels on 1080 lines, 6 on 720 and 18 on 2160: what is asked for is pixels.
        let face = Face::read(FILE_BYTES).unwrap();
        let texel = |pixels: f32| pixels / face.cap as f32 * UNIT / face.em as f32;
        // A stem of H is so many texels of the letter wide, as the atlas says at 200 pixels.
        let stems = through('H', 200.0).iter().sum::<f32>() * 0.5 / texel(200.0);
        assert!((8.0..12.0).contains(&stems), "{stems} texels");
        for (lines, least) in [(720, 14.0), (1080, 9.0), (2160, 9.0)] {
            for pixels in [least, 9.0, 14.0, 24.0, 60.0, 200.0].into_iter().filter(|p| *p >= least) {
                let row = through('H', pixels);
                assert!(row.iter().all(|c| (0.0..=1.0).contains(c)), "{lines} lines, {pixels} pixels: {row:?}");
                // H is much the same on both sides, so each half of the row holds one stem.
                let half = row.len() / 2;
                let (left, right) = (row[..half].iter().sum::<f32>(), row[half..].iter().sum::<f32>());
                let (wanted, legs) = (stems * texel(pixels), |run: &[f32]| run.iter().filter(|c| **c >= 0.5).count());
                // Each stem covers as much of a row as it is wide, give or take a third of a pixel: it does not
                // thin or fade as the letter gets small.
                assert!((left - wanted).abs() <= 0.34 && (right - wanted).abs() <= 0.34, "{lines} lines, {pixels} pixels: stems of {wanted} against {left} and {right}: {row:?}");
                // Both can be told apart: between them a pixel is nearly bare.
                assert!(legs(&row[..half]) >= 1 && legs(&row[half..]) >= 1 && row[half - 2..half + 2].iter().any(|c| *c <= 0.25),
                    "{lines} lines, {pixels} pixels: {row:?}");
                // Nothing spreads past them: the row holds the two stems and no more. Each edge is over in two pixels.
                assert!((left + right - 2.0 * wanted).abs() <= 0.34, "{lines} lines, {pixels} pixels: {row:?}");
                let edge = |run: &[f32]| run.iter().filter(|c| **c > 0.001 && **c < 0.999).count();
                assert!(edge(&row[..half]) <= 4 && edge(&row[half..]) <= 4, "{lines} lines, {pixels} pixels: {row:?}");
            }
        }
    }

    #[test]
    fn a_space_carries_a_quarter_of_an_em_and_an_unknown_letter_half() {
        let face = Face::read(FILE_BYTES).unwrap();
        assert!((face.wide("A A") - face.wide("AA") - SPACE).abs() < 1.0);
        assert!((face.wide("AΩA") - face.wide("AA") - UNIT * 0.5).abs() < 1.0);
        assert_eq!(face.set("Ω").0.len(), 0);
    }
}
