//! A stroke font for instruments: every letter is a few straight lines on a grid 4 wide and 6 tall.
//! It needs no texture and stays sharp at any size.

/// Lines separated by `|`; each point is two digits, x then y, up from the foot of the letter.
fn strokes(glyph: char) -> &'static str {
    match glyph {
        // A button by its letter. [`write`] can draw the place instead.
        'Ⓐ' => strokes('A'),
        'Ⓑ' => strokes('B'),
        'Ⓧ' => strokes('X'),
        'Ⓨ' => strokes('Y'),
        'A' => "00 04 26 44 40|02 42",
        'B' => "00 06 36 45 44 33 03|33 42 41 30 00",
        'C' => "45 36 16 05 01 10 30 41",
        'D' => "00 06 26 44 42 20 00",
        'E' => "46 06 00 40|03 33",
        'F' => "46 06 00|03 33",
        'G' => "45 36 16 05 01 10 30 41 43 23",
        'H' => "00 06|40 46|03 43",
        'I' => "10 30|20 26|16 36",
        'J' => "01 10 30 41 46",
        'K' => "00 06|02 46|13 40",
        'L' => "06 00 40",
        'M' => "00 06 23 46 40",
        'N' => "00 06 40 46",
        'O' | '0' => "10 01 05 16 36 45 41 30 10",
        'P' => "00 06 36 45 44 33 03",
        'Q' => "10 01 05 16 36 45 41 30 10|22 40",
        'R' => "00 06 36 45 44 33 03|23 40",
        'S' => "01 10 30 41 42 33 13 04 05 16 36 45",
        'T' => "06 46|26 20",
        'U' => "06 01 10 30 41 46",
        'V' => "06 20 46",
        'W' => "06 10 23 30 46",
        'X' => "00 46|06 40",
        'Y' => "06 23 46|23 20",
        'Z' => "06 46 00 40",
        '1' => "14 26 20|10 30",
        '2' => "05 16 36 45 44 00 40",
        '3' => "05 16 36 45 44 33 13|33 42 41 30 10 01",
        '4' => "30 36 02 42",
        '5' => "46 06 03 33 42 41 30 10 01",
        '6' => "45 36 16 05 01 10 30 41 42 33 03",
        '7' => "06 46 10",
        '8' => "13 04 05 16 36 45 44 33 13 02 01 10 30 41 42 33",
        '9' => "01 10 30 41 45 36 16 05 04 13 43",
        '.' => "20 20",
        ',' => "21 10",
        ':' => "24 24|21 21",
        '-' => "13 33",
        '+' => "03 43|21 25",
        '/' => "00 46",
        '(' => "36 24 22 30",
        ')' => "16 24 22 10",
        '<' => "35 13 31",
        '>' => "15 33 11",
        '=' => "14 34|12 32",
        '%' => "00 46|05 15|31 41",
        '©' => "10 01 05 16 36 45 41 30 10|34 24 13 22 32",
        ';' => "24 24|21 10",
        '!' => "26 22|20 20",
        '"' => "16 14|36 34",
        '\'' => "26 24",
        '&' => "40 04 05 16 25 24 02 01 10 20 42",
        '@' => "41 30 10 01 05 16 36 45 42 32 22 13 24 34 33",
        '#' => "10 16|30 36|02 42|04 44",
        '$' => "01 41 43 03 05 45|26 20",
        '*' => "25 21|04 42|44 02",
        '_' => "00 40",
        '?' => "05 16 36 45 44 23 22|20 20",
        _ => "",
    }
}

/// The four buttons as they lie, with one of them full: the near one, the right, the left and the far one.
fn places(glyph: char) -> &'static str {
    match glyph {
        'Ⓐ' => "10 30 32 12 10|20 22|11 31|03 03|43 43|26 26",
        'Ⓑ' => "22 42 44 24 22|32 34|23 43|20 20|03 03|26 26",
        'Ⓧ' => "02 22 24 04 02|12 14|03 23|20 20|43 43|26 26",
        'Ⓨ' => "14 34 36 16 14|24 26|15 35|20 20|03 03|43 43",
        _ => "",
    }
}

/// From one letter to the next, in grid steps.
const ADVANCE: f32 = 5.6;
const TALL: f32 = 6.0;

/// Width of a line of text, as a multiple of the height of its capitals.
pub fn width(text: &str) -> f32 {
    let letters = text.chars().count() as f32;
    if letters == 0.0 { 0.0 } else { (letters * ADVANCE - (ADVANCE - 4.0)) / TALL }
}

/// Whether there is anything to draw for this letter.
pub fn draws(letter: char) -> bool {
    !strokes(letter.to_ascii_uppercase()).is_empty()
}

/// Hands over every line of the text, with the four buttons as letters or `by_place`, from its foot at the left, in multiples of the height of its
/// capitals. Small letters are drawn as capitals.
pub fn write(text: &str, by_place: bool, mut line: impl FnMut([f32; 2], [f32; 2])) {
    for (i, letter) in text.chars().enumerate() {
        let place = if by_place { places(letter) } else { "" };
        for stroke in if place.is_empty() { strokes(letter.to_ascii_uppercase()) } else { place }.split('|') {
            let mut points = stroke.split_ascii_whitespace().map(|p| {
                let digit = |k: usize| f32::from(p.as_bytes()[k] - b'0');
                [(i as f32 * ADVANCE + digit(0)) / TALL, digit(1) / TALL]
            });
            let Some(mut from) = points.next() else { continue };
            for to in points {
                line(from, to);
                from = to;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_letter_stays_on_the_grid() {
        for letter in ('A'..='Z').chain('0'..='9').chain(".,:-+/()<>=!?\"'%&@#$*_;ⒶⒷⓍⓎ".chars()) {
            let mut lines = 0;
            write(&letter.to_string(), true, |a, b| {
                lines += 1;
                for p in [a, b] {
                    assert!((0.0..=0.67).contains(&p[0]) && (0.0..=1.0).contains(&p[1]), "{letter}");
                }
            });
            assert!(lines > 0, "{letter} has no strokes");
        }
    }

    #[test]
    fn text_fills_the_width_it_claims() {
        let mut right = 0.0f32;
        write("HM", false, |a, b| right = right.max(a[0]).max(b[0]));
        assert!((right - width("HM")).abs() < 1e-5);
    }
}
