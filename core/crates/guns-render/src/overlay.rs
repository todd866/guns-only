//! Lines and lettering drawn over the finished picture, always at the display's full size.
//!
//! A separate pass with nothing shared, so that instruments stay sharp whatever size the scene is
//! drawn at, and nothing in the scene can cover them.

use std::borrow::Cow;
use std::sync::Arc;

use crate::gpu::Gpu;
use crate::lettering;
use crate::typeface::{self, UNIT};
use crate::wgpu;

/// One straight line with round ends, or a box when it has corners, in pixels from the top left. Colour is linear light.
/// A third kind is a letter of the typeface: [`Stroke::corner`] is [`LETTER`] and more, by the glyph's number, `ends`
/// is the box of its cell and `width` its height. It is one more instance, so that everything is drawn in the order
/// it was drawn in.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
struct Stroke {
    ends: [f32; 4],
    width: f32,
    color: [f32; 4],
    corner: f32,
}

/// What is added to a glyph's number to say a stroke is that letter.
const LETTER: f32 = 4096.0;
/// The corner of a stroke that is the [`Photo`]: `ends` is its box and `color` the part of it that is shown.
const PHOTO: f32 = 8192.0;

/// A picture to lay on a page, such as the country on the map: row after row from the top left. It goes to the card once.
#[derive(Clone, Debug, PartialEq)]
pub struct Photo {
    size: [u32; 2],
    texels: Vec<[u8; 4]>,
}

impl Photo {
    /// `colors` are linear light, as every [`Ink`] is.
    pub fn new(size: [u32; 2], colors: impl Iterator<Item = [f32; 3]>) -> Photo {
        // A power for every colour of every texel would take longer than all the rest.
        const SHADES: usize = 4096;
        let shades: Vec<u8> = (0..SHADES).map(|i| {
            let v = i as f32 / (SHADES - 1) as f32;
            ((if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }) * 255.0 + 0.5) as u8
        }).collect();
        let stored = |v: f32| shades[(v.clamp(0.0, 1.0) * (SHADES - 1) as f32 + 0.5) as usize];
        let texels: Vec<_> = colors.map(|[r, g, b]| [stored(r), stored(g), stored(b), 255]).collect();
        assert_eq!(texels.len(), (size[0] * size[1]) as usize, "a picture has every row whole");
        Photo { size, texels }
    }
}
/// The four buttons of a pad, as [`Overlay::text`] draws them.
const BUTTONS: [char; 4] = ['Ⓐ', 'Ⓑ', 'Ⓧ', 'Ⓨ'];
/// How wide a button is, in capitals.
const BUTTON: f32 = 1.3;

impl Stroke {
    fn is_letter(&self) -> bool {
        self.corner >= LETTER
    }
}

/// Everything to draw this frame. Places are in units of which 1080 fill the height, from the top
/// left, whatever the display.
#[derive(Clone, Debug, PartialEq)]
pub struct Overlay {
    strokes: Vec<Stroke>,
    /// One contiguous set of luminous strokes, between the outside view and the ordinary controls.
    projection: Option<(std::ops::Range<u32>, f32)>,
    scale: f32,
    pub width: f32,
    /// Draw the four buttons of a controller as they lie, and not by letters that may be printed elsewhere on this one.
    pub by_place: bool,
    /// How tall the smallest letters drawn so far are, in pixels, and where all of them are.
    smallest: f32,
    words: [f32; 4],
    /// Each thing that is written, and where: left, top, right and bottom, in the units of `width`.
    labels: Vec<(String, [f32; 4])>,
    photo: Option<Arc<Photo>>,
}

pub const HEIGHT: f32 = 1080.0;

/// How the game shows a line of words before it is set. The renderer knows nothing of sentences: the game hands
/// this over once with [`set_shown`], and until then every line is set as it is written.
pub type Shown = fn(&str) -> Cow<'_, str>;
static SHOWN: std::sync::RwLock<Option<Shown>> = std::sync::RwLock::new(None);

/// See [`Shown`].
pub fn set_shown(shown: Shown) {
    *SHOWN.write().unwrap_or_else(|e| e.into_inner()) = Some(shown);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Middle,
    Right,
}

/// Red, green and blue as linear light, then how solid.
pub type Ink = [f32; 4];

impl Overlay {
    pub fn new(display: (u32, u32)) -> Overlay {
        let scale = display.1.max(1) as f32 / HEIGHT;
        Overlay { strokes: Vec::new(), projection: None, scale, width: display.0 as f32 / scale, by_place: false, smallest: 0.0, words: [0.0; 4], labels: Vec::new(), photo: None }
    }

    /// Everything written so far and the box it fills: left, top, right and bottom, in the units of [`Overlay::width`].
    pub fn labels(&self) -> &[(String, [f32; 4])] {
        &self.labels
    }

    /// Nothing is written there yet: left, top, right and bottom.
    /// Every box with corners drawn so far, as [`Overlay::labels`] gives words: left, top, right and bottom in the units of
    /// [`Overlay::width`], then its ink. A test finds the row a line stands in by these.
    pub fn panels(&self) -> impl Iterator<Item = ([f32; 4], Ink)> + '_ {
        self.strokes.iter().filter(|s| !s.is_letter() && s.corner > 0.0).map(|s| {
            // A box is kept as its line through the middle and how thick it is.
            let ([x0, _, x1, y], half) = (s.ends, s.width * 0.5);
            ([x0 / self.scale, (y - half) / self.scale, x1 / self.scale, (y + half) / self.scale], s.color)
        })
    }

    pub fn is_clear(&self, [l, t, r, b]: [f32; 4]) -> bool {
        self.labels.iter().all(|(_, [left, top, right, bottom])| *left >= r || *right <= l || *top >= b || *bottom <= t)
    }

    /// Keep this room for something drawn without words, so that nothing is written over it.
    pub fn keep(&mut self, room: [f32; 4]) {
        self.labels.push((String::new(), room));
    }

    /// Draw this if the room that its words take together is free, and leave all of it out if anything is written there.
    pub fn where_clear(&mut self, draw: impl FnOnce(&mut Overlay)) -> bool {
        self.where_clear_by(0.0, draw)
    }

    /// The same, with so much room left around it.
    pub fn where_clear_by(&mut self, apart: f32, draw: impl FnOnce(&mut Overlay)) -> bool {
        let (strokes, labels, smallest, words) = (self.strokes.len(), self.labels.len(), self.smallest, self.words);
        draw(self);
        let new = self.labels.split_off(labels);
        let around = |[l, t, r, b]: [f32; 4], (_, at): &(String, [f32; 4])| [l.min(at[0]), t.min(at[1]), r.max(at[2]), b.max(at[3])];
        let [l, t, r, b] = new.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], around);
        let clear = new.is_empty() || self.is_clear([l - apart, t - apart, r + apart, b + apart]);
        if clear {
            self.labels.extend(new);
        } else {
            self.strokes.truncate(strokes);
            (self.smallest, self.words) = (smallest, words);
        }
        clear
    }

    /// How tall the smallest letters drawn are, in pixels: what there is to read at its least. 0 if there are none.
    pub fn smallest_text(&self) -> f32 {
        self.smallest
    }

    /// Where every letter drawn is, as [`Overlay::bounds`]: all 0 until there are any.
    pub fn text_bounds(&self) -> [f32; 4] {
        self.words
    }

    pub fn is_empty(&self) -> bool {
        self.strokes.is_empty()
    }

    /// Left, top, right and bottom of everything drawn, in pixels.
    pub fn bounds(&self) -> [f32; 4] {
        self.strokes.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, s| {
            let ([x0, y0, x1, y1], half) = (s.ends, s.width * 0.5);
            if s.is_letter() {
                return [b[0].min(x0), b[1].min(y0), b[2].max(x1), b[3].max(y1)];
            }
            let past = if s.corner != 0.0 { 0.0 } else { half };
            [b[0].min(x0.min(x1) - past), b[1].min(y0.min(y1) - half), b[2].max(x0.max(x1) + past), b[3].max(y0.max(y1) + half)]
        })
    }

    /// How many strokes are drawn this frame, and how many of them are letters.
    pub fn counted(&self) -> (usize, usize) {
        (self.strokes.len(), self.strokes.iter().filter(|s| s.is_letter()).count())
    }

    pub fn line(&mut self, from: [f32; 2], to: [f32; 2], width: f32, ink: Ink) {
        let s = self.scale;
        // Thinner than a pixel would flicker, so it fades instead.
        let px = width * s;
        let color = [ink[0], ink[1], ink[2], ink[3] * px.min(1.0)];
        self.strokes.push(Stroke {
            ends: [from[0] * s, from[1] * s, to[0] * s, to[1] * s],
            width: px.max(1.0),
            color,
            corner: 0.0,
        });
    }

    pub fn ring(&mut self, middle: [f32; 2], radius: f32, width: f32, ink: Ink) {
        const SIDES: usize = 20;
        let at = |i: usize| {
            let (s, c) = (i as f32 / SIDES as f32 * core::f32::consts::TAU).sin_cos();
            [middle[0] + radius * s, middle[1] + radius * c]
        };
        for i in 0..SIDES {
            self.line(at(i), at(i + 1), width, ink);
        }
    }

    /// A filled shape with straight sides, drawn a pixel row at a time, so that it is right at any size and on any
    /// display. Its sides are not antialiased: it is for the icons, which are never thin.
    pub fn polygon(&mut self, points: &[[f32; 2]], ink: Ink) {
        let s = self.scale;
        let px: Vec<[f32; 2]> = points.iter().map(|p| [p[0] * s, p[1] * s]).collect();
        let Some(top) = px.iter().map(|p| p[1]).reduce(f32::min) else { return };
        let bottom = px.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
        let mut y = top.floor() + 0.5;
        while y <= bottom {
            // Where this row crosses the shape's sides: between one crossing and the next it is inside.
            let mut cuts = Vec::new();
            for (a, b) in px.iter().zip(px.iter().cycle().skip(1)) {
                if (a[1] <= y && b[1] > y) || (b[1] <= y && a[1] > y) {
                    cuts.push(a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]));
                }
            }
            cuts.sort_by(f32::total_cmp);
            for pair in cuts.as_chunks::<2>().0 {
                if pair[1] - pair[0] > 0.5 {
                    self.strokes.push(Stroke { ends: [pair[0], y, pair[1], y], width: 1.0, color: ink, corner: 0.0 });
                }
            }
            y += 1.0;
        }
    }

    /// A filled box with rounded corners.
    pub fn panel(&mut self, top_left: [f32; 2], size: [f32; 2], corner: f32, ink: Ink) {
        let s = self.scale;
        let (left, middle, right) = (top_left[0] * s, (top_left[1] + size[1] * 0.5) * s, (top_left[0] + size[0]) * s);
        self.strokes.push(Stroke {
            ends: [left, middle, right, middle],
            width: size[1] * s,
            color: ink,
            corner: (corner * s).max(0.01),
        });
    }

    /// A picture, smooth at any size: `room` is its left, top, right and bottom on the page and `part` the same of the picture,
    /// from nought to one. A page has one.
    pub fn photo(&mut self, room: [f32; 4], part: [f32; 4], photo: &Arc<Photo>) {
        self.strokes.push(Stroke { ends: room.map(|v| v * self.scale), width: 0.0, color: part, corner: PHOTO });
        self.photo = Some(photo.clone());
    }

    /// Translucent instrument glass, drawn in the same pass as the markings.
    /// Negative radius distinguishes a lens without changing the stroke layout.
    pub fn lens(&mut self, at: [f32;2], size: [f32;2], radius:f32, tint: Ink) {
        self.panel(at,size,radius.min(size[0].min(size[1])*0.5),tint);
        self.strokes.last_mut().unwrap().corner *= -1.;
    }

    /// Whether [`Overlay::text`] has anything to draw for this letter.
    pub fn draws(letter: char) -> bool {
        typeface::face().is_none_or(|face| face.draws(letter)) || lettering::draws(letter)
    }

    /// How wide [`Overlay::text`] makes this line.
    pub fn text_width(text: &str, height: f32) -> f32 {
        let shown = SHOWN.read().unwrap_or_else(|e| e.into_inner()).map(|shown| shown(text));
        Self::as_written_width(shown.as_deref().unwrap_or(text), height)
    }

    /// How wide a line is set as it is written, as [`Overlay::as_written`] sets it.
    pub fn as_written_width(text: &str, height: f32) -> f32 {
        match typeface::face() {
            Some(face) if !text.chars().any(Self::is_button) => face.wide(text) * height / face.cap as f32,
            Some(face) => {
                let cap = height / face.cap as f32;
                let last = text.chars().filter(|c| Self::is_button(*c)).count();
                text.split(Self::is_button).enumerate().map(|(i, run)| {
                    let [before, after] = Self::gaps(run, i, last);
                    (before + face.wide(run) + after) * cap + if i > 0 { BUTTON * height } else { 0.0 }
                }).sum()
            }
            None => Self::figures_width(text, height),
        }
    }

    /// The spaces between a run of words and the buttons on each side of it, in 1/1024 em. A line that is set begins and
    /// ends at its ink, so they have to be added. A run of nothing but spaces has them once.
    fn gaps(run: &str, at: usize, last: usize) -> [f32; 2] {
        let spaces = |n: usize| n as f32 * typeface::SPACE;
        let (words, all) = (run.trim_matches(' '), run.len());
        if words.is_empty() {
            return [if at > 0 && at < last { spaces(all) } else { 0.0 }, 0.0];
        }
        let (before, after) = (all - run.trim_start_matches(' ').len(), all - run.trim_end_matches(' ').len());
        [if at > 0 { spaces(before) } else { 0.0 }, if at < last { spaces(after) } else { 0.0 }]
    }

    /// One of the four buttons of a pad, which are drawn and not set.
    pub fn is_button(letter: char) -> bool {
        BUTTONS.contains(&letter)
    }

    /// Words in the typeface, their capitals `height` tall and standing on `y`, with the four buttons as round
    /// keys. Until a shell hands the typeface over, they are drawn as [`Overlay::figures`].
    pub fn text(&mut self, text: &str, at: [f32; 2], align: Align, height: f32, ink: Ink) {
        let shown = SHOWN.read().unwrap_or_else(|e| e.into_inner()).map(|shown| shown(text));
        self.as_written(shown.as_deref().unwrap_or(text), at, align, height, ink);
    }

    /// The same, set exactly as written: for a key cap, a plate or a sign, which keep their capitals.
    pub fn as_written(&mut self, text: &str, at: [f32; 2], align: Align, height: f32, ink: Ink) {
        let Some(face) = typeface::face() else { return self.figures(text, at, align, height, ink) };
        let wide = Self::as_written_width(text, height);
        let mut pen = at[0] - wide * [0.0, 0.5, 1.0][align as usize];
        self.labels.push((text.to_owned(), [pen, at[1] - height, pen + wide, at[1]]));
        self.record_text(height, [pen, at[1] - height, pen + wide, at[1]]);
        let mut buttons = text.chars().filter(|c| Self::is_button(*c));
        let (last, cap) = (buttons.clone().count(), height / face.cap as f32);
        for (i, run) in text.split(Self::is_button).enumerate() {
            if i > 0 {
                pen += self.button(pen, at[1], height, buttons.next(), ink);
            }
            let [before, after] = Self::gaps(run, i, last);
            pen += before * cap;
            pen += self.run(face, run, pen, at[1], height, ink) + after * cap;
        }
    }

    /// A run of letters in the typeface from `left`, standing on `y`: how wide it is.
    fn run(&mut self, face: &typeface::Face, text: &str, left: f32, y: f32, height: f32, ink: Ink) -> f32 {
        let (unit, s) = (height / face.cap as f32, self.scale);
        let texel = unit * UNIT / face.em as f32;
        let (placed, wide) = face.set(text);
        for p in placed {
            let g = &face.glyphs[p.glyph as usize];
            // The cell's bottom stands `foot` below the line (`foot` is negative) and it is `high` texels tall.
            let (x, top) = (left + (p.x + g.left as f32) * unit, y - height + (p.y - g.foot as f32) * unit - f32::from(g.high) * texel);
            let (w, h) = (g.wide as f32 * texel, g.high as f32 * texel);
            self.strokes.push(Stroke { ends: [x, top, x + w, top + h].map(|v| v * s), width: h * s, color: ink, corner: LETTER + f32::from(p.glyph) });
        }
        wide * unit
    }

    /// A round white key with its letter in it, or with [`Overlay::by_place`] the four keys as they lie and the one
    /// asked for full. It stands on the line `y` from `left`, and is [`BUTTON`] capitals wide.
    fn button(&mut self, left: f32, y: f32, height: f32, letter: Option<char>, ink: Ink) -> f32 {
        let alpha = ink[3];
        // Dark words stand on a light key cap already: no white key shows there, so the letter is as tall as the words.
        let on_cap = ink[0] + ink[1] + ink[2] < 1.0;
        let light = [0.93, 0.94, 0.96];
        let key = if on_cap { ink } else { [light[0], light[1], light[2], alpha] };
        let (across, middle) = (BUTTON * height, [left + BUTTON * height * 0.5, y - height * 0.5]);
        if self.by_place {
            // Round a pad: Y above, A below, B to the right and X to the left.
            for (place, [dx, dy]) in [(Some('Ⓨ'), [0.0, -1.0]), (Some('Ⓐ'), [0.0, 1.0]), (Some('Ⓑ'), [1.0, 0.0]), (Some('Ⓧ'), [-1.0, 0.0])] {
                let (r, full) = (height * 0.27, place == letter);
                let at = [middle[0] + dx * height * 0.37 - r, middle[1] + dy * height * 0.37 - r];
                self.panel(at, [2.0 * r, 2.0 * r], r, if full { key } else { [key[0], key[1], key[2], alpha * 0.22] });
            }
        } else {
            let r = across * 0.5;
            if !on_cap {
                self.panel([left, middle[1] - r], [across, across], r, key);
            }
            // The letter of the key, without its ring: A stands 0x2475 after the circled A.
            let letter = char::from_u32(letter.unwrap_or('Ⓐ') as u32 - 0x2475).unwrap_or('A');
            let (tall, face) = (if on_cap { height } else { height * 0.6 }, typeface::face().expect("a button is drawn with the typeface"));
            let word = letter.to_string();
            self.run(face, &word, middle[0] - Self::text_width(&word, tall) * 0.5, middle[1] + tall * 0.5, tall, [0.02, 0.05, 0.08, alpha]);
        }
        across
    }

    pub fn figures_width(text: &str, height: f32) -> f32 {
        lettering::width(text) * height
    }

    /// Figures in the line lettering, made for instruments: their capitals `height` tall and standing on `y`.
    pub fn figures(&mut self, text: &str, at: [f32; 2], align: Align, height: f32, ink: Ink) {
        let wide = lettering::width(text) * height;
        let left = at[0] - wide * [0.0, 0.5, 1.0][align as usize];
        self.labels.push((text.to_owned(), [left, at[1] - height, left + wide, at[1]]));
        self.record_text(height,[left,at[1]-height,left+wide,at[1]]);
        lettering::write(text, self.by_place, |a, b| {
            let place = |p: [f32; 2]| [left + p[0] * height, at[1] - p[1] * height];
            self.line(place(a), place(b), height * 0.11, ink);
        });
    }

    /// Stroke lettering on a plane seen from an angle. Map the pen and the
    /// four corners of the word through the same projection as its bezel.
    pub fn text_on_plane(&mut self, text: &str, centre: [f32;2], height: f32, ink: Ink, map: impl Fn([f32;2])->[f32;2]) {
        let half = Self::figures_width(text,height)*0.5;
        let [x,y] = centre;
        let [a,b,c,d] = [[x-half,y-height*0.5],[x+half,y-height*0.5],[x-half,y+height*0.5],[x+half,y+height*0.5]].map(&map);
        let size = |p: [f32;2],q: [f32;2]| (p[0]-q[0]).hypot(p[1]-q[1]);
        let mut bounds = [a[0],a[1],a[0],a[1]];
        for [x,y] in [b,c,d] {
            let [l,t,r,b] = bounds;
            bounds = [l.min(x),t.min(y),r.max(x),b.max(y)];
        }
        self.labels.push((text.to_owned(), bounds));
        self.record_text(size(a,c).min(size(b,d)),bounds);
        let place = |p: [f32;2]| map([x-half+p[0]*height,y+(0.5-p[1])*height]);
        lettering::write(text,self.by_place,|a,b| self.line(place(a),place(b),height*0.11,ink));
    }

    fn record_text(&mut self, height: f32, bounds: [f32;4]) {
        let [x,y,u,v] = bounds.map(|p| p*self.scale);
        let h = height*self.scale;
        self.smallest = if self.smallest == 0.0 { h } else { self.smallest.min(h) };
        let [l,t,r,b] = self.words;
        self.words = [if l==0.0 { x } else { l.min(x) },if t==0.0 { y } else { t.min(y) },r.max(u),b.max(v)];
    }

    /// Clip projected strokes without changing their angular position. Keep round caps inside too.
    pub fn clip_lines_since(&mut self, from: usize, rect: [f32; 4]) {
        let [l,t,r,b] = rect.map(|v| v*self.scale);
        let mut i = 0;
        self.strokes.retain_mut(|s| {
            i += 1;
            if i <= from || s.is_letter() { return true; }
            let h = s.width*0.5;
            let [x,y,u,v] = s.ends;
            let (dx,dy) = (u-x,v-y);
            let (mut lo,mut hi) = (0.0f32,1.0f32);
            for (delta,room) in [(-dx,x-l-h),(dx,r-x-h),(-dy,y-t-h),(dy,b-y-h)] {
                if delta < 0.0 { lo = lo.max(room/delta); }
                else if delta > 0.0 { hi = hi.min(room/delta); }
                else if room < 0.0 { return false; }
            }
            if lo >= hi { return false; }
            s.ends = [x+lo*dx,y+lo*dy,x+hi*dx,y+hi*dy];
            true
        });
    }

    /// Leave a clear disc under a line symbol, allowing for round ends and
    /// the outline to come. Keep paired strokes (a corner or a dash) together.
    pub fn clear_disc_since(&mut self, from: usize, centre: [f32; 2], radius: f32, edge: f32, group: usize) {
        let [x, y] = centre.map(|v| v * self.scale);
        let gap = radius * self.scale + edge * 0.5;
        let outside = |s: &Stroke| {
            let [a, b, u, v] = s.ends;
            let (dx, dy) = (u - a, v - b);
            let along = ((x - a)*dx + (y - b)*dy) / (dx*dx + dy*dy).max(f32::EPSILON);
            let t = along.clamp(0.0, 1.0);
            (a + t*dx - x).powi(2) + (b + t*dy - y).powi(2) > (gap + s.width * 0.5).powi(2)
        };
        let mut keep = from;
        let end = self.strokes.len();
        for start in (from..end).step_by(group) {
            let next = (start + group).min(end);
            if self.strokes[start..next].iter().all(|s| !s.is_letter() && outside(s)) {
                if keep != start { self.strokes.copy_within(start..next, keep); }
                keep += next - start;
            }
        }
        self.strokes.truncate(keep);
    }

    /// Put a dark edge under everything drawn since `from`, so that it reads against a bright sky.
    pub fn shade_since(&mut self, from: usize, ink: Ink) {
        self.outline_since(from, ink, 2.2 * self.scale);
    }

    /// At least one pixel of contrast on each side of a flight symbol.
    pub fn edge_width(&self, width: f32) -> f32 {
        (width * self.scale).max(2.0)
    }

    /// Keep the outline visible even on a small framebuffer in bright sun.
    pub fn outline_since(&mut self, from: usize, ink: Ink, edge: f32) {
        let under: Vec<Stroke> =
            self.strokes[from..].iter().filter(|s| s.corner >= 0. && !s.is_letter()).map(|s| Stroke { width: s.width + edge, color: ink, ..*s }).collect();
        self.strokes.splice(from..from, under);
    }

    /// Draw this group as light from a single source. The caller assigns relative
    /// intensity to each symbol. Do not bake the dimmer into the 8-bit mask.
    pub fn project_since(&mut self, from: usize, drive: f32, intensity: impl Fn(Ink) -> f32) {
        let end = self.mark();
        if end == from { return; }
        assert!(self.projection.is_none());
        for stroke in &mut self.strokes[from..].iter_mut().filter(|s| !s.is_letter()) {
            stroke.color[0] = intensity(stroke.color).clamp(0.0, 1.0);
        }
        self.projection = Some((from as u32..end as u32, drive.clamp(0.0, 1.0)));
    }

    /// Cards among the lines that shine on the glass. There they are bright all over and hide their own words, so there are none.
    pub fn projected_cards(&self) -> usize {
        self.projection.iter().flat_map(|(range, _)| &self.strokes[range.start as usize..range.end as usize])
            .filter(|s| !s.is_letter() && s.corner > 0.0).count()
    }

    /// Projector artwork for the modelling tools. Endpoints and diameter in display
    /// pixels, then intensity before the dimmer. Excludes unrelated controls and panels.
    pub fn projected_lines(&self) -> impl Iterator<Item = ([f32; 4], f32, f32)> + '_ {
        self.projection.iter().flat_map(|(range, _)| {
            self.strokes[range.start as usize..range.end as usize].iter()
                .filter(|s| s.corner == 0.0)
                .map(|s| (s.ends, s.width, s.color[0] * s.color[3]))
        })
    }

    /// Estimate the contrast of a full-coverage stroke and its edge over
    /// a uniform background. Uses linear light and the projector's peak
    /// response. This is a layout check, independent of GPU rasterisation.
    pub fn digit_contrast(&self, bounds: [f32;4], background: f32) -> Option<f32> {
        let [l,t,r,b] = bounds.map(|v| v*self.scale);
        let mut least = f32::INFINITY;
        let luminance = |[r,g,b,_]: Ink| 0.2126*r + 0.7152*g + 0.0722*b;
        for (i,stroke) in self.strokes.iter().enumerate() {
            let [x,y,u,v] = stroke.ends;
            if stroke.corner != 0.0 || x.min(u)<l || x.max(u)>r || y.min(v)<t || y.max(v)>b { continue; }
            let (core,edge) = if let Some((_,drive)) = self.projection.as_ref()
                .filter(|(range,_)| range.contains(&(i as u32)))
            {
                let light = 3.0738605 * drive * drive * stroke.color[0] * stroke.color[3];
                let weight = light / (1.0+light);
                let shade = (drive/0.3).min(1.0);
                let cover = 0.94*shade*shade*(3.0-2.0*shade);
                (weight + background*(1.0-cover),background*(1.0-cover))
            } else {
                if luminance(stroke.color)<0.4 { continue; }
                let Some(border) = self.strokes[..i].iter().rev().find(|s| s.ends == stroke.ends && s.width > stroke.width)
                    else { continue };
                let blend = |ink: Ink| luminance(ink)*ink[3] + background*(1.0-ink[3]);
                (blend(stroke.color),blend(border.color))
            };
            least = least.min((core+0.05)/(edge+0.05));
        }
        least.is_finite().then_some(least)
    }

    /// Where the next thing drawn will be, for [`Overlay::shade_since`].
    pub fn mark(&self) -> usize {
        self.strokes.len()
    }

    /// Everything drawn since `from`, at `alpha` of its strength: for what is coming or going away.
    pub fn fade_since(&mut self, from: usize, alpha: f32) {
        for stroke in &mut self.strokes[from..] {
            stroke.color[3] *= alpha;
        }
    }
}

pub struct OverlayPass {
    pipeline: wgpu::RenderPipeline,
    expose: wgpu::RenderPipeline,
    project: wgpu::RenderPipeline,
    plate: Option<Plate>,
    tiles: Tiles,
    /// The display, then what the shader needs to find a letter in the atlas. Written afresh each frame, the letters once.
    screen: wgpu::Buffer,
    group: wgpu::BindGroup,
    strokes: wgpu::Buffer,
    layout: wgpu::BindGroupLayout,
    fine: wgpu::Sampler,
    /// The typeface's atlas, once a shell has handed the typeface over. Until then a blank texel is bound.
    atlas: Option<wgpu::Texture>,
    /// The picture of the page that was open last. Until there is one a blank texel is bound.
    photo: Option<Arc<Photo>>,
    bound: Bound,
}

/// What the group binds beside the display's buffer.
struct Bound {
    atlas: wgpu::TextureView,
    photo: wgpu::TextureView,
}

/// How many letters the shader can be told of. A file with more is not read.
const CELLS: usize = 256;
/// Where the letters' cells are written in the display's buffer: after its four vectors.
const CELLS_AT: usize = 64;

/// Reuse a single byte per pixel. There is no copy or readback of the scene.
struct Plate {
    size: (u32, u32),
    mask: crate::Target,
    group: wgpu::BindGroup,
}

/// Only run the compositor over tiles that contain projected lines. A tile
/// appears once even when several letters cross it. Reuse the lists each frame.
#[derive(Default)]
struct Tiles {
    used: Vec<bool>,
    rects: Vec<[f32; 4]>,
}

impl Tiles {
    fn cover(&mut self, (w,h): (u32,u32), lines: &[Stroke]) {
        const SIDE: u32 = 64;
        let (cols, rows) = (w.max(1).div_ceil(SIDE), h.max(1).div_ceil(SIDE));
        self.used.clear();
        self.used.resize((cols * rows) as usize, false);
        self.rects.clear();
        let tile = |p: f32| p as u32 / SIDE;
        for s in lines {
            if s.is_letter() { continue; }
            let [x,y,u,v] = s.ends;
            let r = s.width * 0.5 + 1.0;
            // Reject the part of the last tile beyond the actual viewport as well.
            if x.max(u)+r <= 0.0 || y.max(v)+r <= 0.0 || x.min(u)-r >= w as f32 || y.min(v)-r >= h as f32 {
                continue;
            }
            for j in tile(y.min(v)-r)..=tile(y.max(v)+r).min(rows-1) {
                for i in tile(x.min(u)-r)..=tile(x.max(u)+r).min(cols-1) {
                    if !std::mem::replace(&mut self.used[(j*cols+i) as usize], true) {
                        self.rects.push([i*SIDE, j*SIDE, (i+1)*SIDE, (j+1)*SIDE].map(|x| x as f32));
                    }
                }
            }
        }
    }
}

impl OverlayPass {
    /// `format` is what the output stores.
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat) -> OverlayPass {
        let device = &gpu.device;
        let shader = gpu.shader("overlay", &[
            include_str!("shaders/hud-optics.wgsl"), include_str!("shaders/overlay.wgsl"),
        ]);
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("overlay"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let screen = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("overlay size"),
            size: (CELLS_AT + CELLS * 16) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let fine = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("overlay atlas"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            ..Default::default()
        });
        let bound = Bound {
            atlas: Self::texture(gpu, "overlay atlas", wgpu::TextureFormat::R8Unorm, [1, 1], &[255]).create_view(&Default::default()),
            photo: Self::texture(gpu, "overlay picture", wgpu::TextureFormat::Rgba8UnormSrgb, [1, 1], &[255; 4]).create_view(&Default::default()),
        };
        let group = Self::grouped(gpu, &layout, &fine, &screen, &bound);
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("overlay"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let strokes = |format, blend, entry| device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("overlay"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<Stroke>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32, 2 => Float32x4, 3 => Float32],
                })],
            },
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(blend),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let pipeline = strokes(format, wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING, "fs");
        // A line joint is part of a single projected shape. Summing the ends of
        // adjacent segments would leave bright dots on every ring and digit.
        let peak = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Max,
        };
        let expose = strokes(wgpu::TextureFormat::R8Unorm, wgpu::BlendState { color: peak, alpha: peak }, "expose");
        let image = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("HUD mask"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0, visibility: wgpu::ShaderStages::FRAGMENT, count: None,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2, multisampled: false,
                },
            }],
        });
        let optics = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("HUD light"), bind_group_layouts: &[Some(&layout), Some(&image)], immediate_size: 0,
        });
        let project = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("HUD light"), layout: Some(&optics),
            vertex: wgpu::VertexState {
                module: &shader, entry_point: Some("field"), compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<[f32; 4]>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x4],
                })],
            },
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
            depth_stencil: None, multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader, entry_point: Some("project"), compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format, blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None, cache: None,
        });
        OverlayPass { pipeline, expose, project, plate: None, tiles: Tiles::default(), screen, group, layout, fine,
            strokes: stroke_buffer(gpu, 64 << 10), atlas: None, photo: None, bound }
    }

    /// A texture with these rows in it, one after the other.
    fn texture(gpu: &Gpu, label: &str, format: wgpu::TextureFormat, [wide, high]: [u32; 2], bytes: &[u8]) -> wgpu::Texture {
        let size = wgpu::Extent3d { width: wide.max(1), height: high.max(1), depth_or_array_layers: 1 };
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: &texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            bytes,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(bytes.len() as u32 / size.height), rows_per_image: Some(size.height) },
            size,
        );
        texture
    }

    fn grouped(gpu: &Gpu, layout: &wgpu::BindGroupLayout, fine: &wgpu::Sampler, screen: &wgpu::Buffer, bound: &Bound) -> wgpu::BindGroup {
        gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("overlay"),
            layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: screen.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&bound.atlas) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(fine) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&bound.photo) },
            ],
        })
    }

    /// Bring this page's picture to the card the first time it is shown. The last one stays there until another comes.
    fn bring_photo(&mut self, gpu: &Gpu, overlay: &Overlay) {
        let Some(photo) = &overlay.photo else { return };
        if self.photo.as_ref().is_some_and(|p| Arc::ptr_eq(p, photo)) {
            return;
        }
        let texture = Self::texture(gpu, "overlay picture", wgpu::TextureFormat::Rgba8UnormSrgb, photo.size, bytemuck::cast_slice(&photo.texels));
        self.bound.photo = texture.create_view(&Default::default());
        self.group = Self::grouped(gpu, &self.layout, &self.fine, &self.screen, &self.bound);
        self.photo = Some(photo.clone());
    }

    /// Bring the typeface to the card the first frame it is there.
    fn bring_typeface(&mut self, gpu: &Gpu) {
        if self.atlas.is_some() {
            return;
        }
        let Some(face) = typeface::face() else { return };
        let (wide, high) = face.atlas;
        let texture = Self::texture(gpu, "overlay atlas", wgpu::TextureFormat::R8Unorm, [wide as u32, high as u32], &face.bytes);
        self.bound.atlas = texture.create_view(&Default::default());
        self.group = Self::grouped(gpu, &self.layout, &self.fine, &self.screen, &self.bound);
        // What tells a letter's texels from its box on the screen, then every letter's cell.
        let mut cells = vec![0.0f32; CELLS * 4];
        for (i, g) in face.glyphs.iter().enumerate() {
            cells[i * 4..i * 4 + 4].copy_from_slice(&[g.x as f32, g.y as f32, g.wide as f32, g.high as f32]);
        }
        let face = [UNIT / face.em as f32, face.spread, wide as f32, high as f32];
        gpu.queue.write_buffer(&self.screen, 32, bytemuck::bytes_of(&face));
        gpu.queue.write_buffer(&self.screen, CELLS_AT as u64, bytemuck::cast_slice(&cells));
        self.atlas = Some(texture);
    }

    fn expose(&mut self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder, size: (u32,u32), lines: std::ops::Range<u32>) {
        if self.plate.as_ref().is_none_or(|p| p.size != size) {
            let mask = gpu.target("HUD mask", size, wgpu::TextureFormat::R8Unorm, 1);
            let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("HUD mask"), layout: &self.project.get_bind_group_layout(1),
                entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&mask.view) }],
            });
            self.plate = Some(Plate { size, mask, group });
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("HUD mask"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.plate.as_ref().unwrap().mask.view, resolve_target: None, depth_slice: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.expose);
        pass.set_bind_group(0, &self.group, &[]);
        pass.set_vertex_buffer(0, self.strokes.slice(..));
        pass.draw(0..4, lines);
    }

    pub fn draw(&mut self, gpu: &Gpu, overlay: &Overlay, display: (u32, u32), output: &wgpu::TextureView) {
        if overlay.is_empty() {
            return;
        }
        self.bring_typeface(gpu);
        self.bring_photo(gpu, overlay);
        let bytes: &[u8] = bytemuck::cast_slice(&overlay.strokes);
        let offset = bytes.len() as u64;
        let rects = if let Some((lines, _)) = &overlay.projection {
            self.tiles.cover(display, &overlay.strokes[lines.start as usize..lines.end as usize]);
            bytemuck::cast_slice::<_,u8>(&self.tiles.rects)
        } else { &[] };
        let room = offset + rects.len() as u64;
        if room > self.strokes.size() {
            self.strokes = stroke_buffer(gpu, room.next_power_of_two());
        }
        if !rects.is_empty() { gpu.queue.write_buffer(&self.strokes, offset, rects); }
        let (w, h) = (display.0.max(1) as f32, display.1.max(1) as f32);
        let drive = overlay.projection.as_ref().map_or(0.0, |(_, drive)| *drive);
        gpu.queue.write_buffer(&self.screen, 0, bytemuck::bytes_of(&[w, h, 1.0/w, 1.0/h, drive, 0.0, 0.0, 0.0]));
        gpu.queue.write_buffer(&self.strokes, 0, bytes);
        let mut encoder = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("overlay") });
        if let Some((lines, _)) = &overlay.projection {
            self.expose(gpu, &mut encoder, display, lines.clone());
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("overlay"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: output,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.group, &[]);
            pass.set_vertex_buffer(0, self.strokes.slice(..));
            let mut start = 0;
            if let Some((lines, _)) = &overlay.projection {
                if lines.start != 0 { pass.draw(0..4, 0..lines.start); }
                if !self.tiles.rects.is_empty() {
                    pass.set_pipeline(&self.project);
                    pass.set_bind_group(1, &self.plate.as_ref().unwrap().group, &[]);
                    pass.set_vertex_buffer(0, self.strokes.slice(offset..));
                    pass.draw(0..4, 0..self.tiles.rects.len() as u32);
                    pass.set_vertex_buffer(0, self.strokes.slice(..));
                    pass.set_pipeline(&self.pipeline);
                }
                start = lines.end;
            }
            if start < overlay.mark() as u32 { pass.draw(0..4, start..overlay.mark() as u32); }
        }
        gpu.queue.submit([encoder.finish()]);
    }
}

/// Room for a frame's strokes, which are written afresh every time.
fn stroke_buffer(gpu: &Gpu, size: u64) -> wgpu::Buffer {
    gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("overlay strokes"),
        size,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mask_includes_both_sides_of_a_tile_edge_and_never_adds_light_twice() {
        let mut o = Overlay::new((1920,1080));
        o.line([-3.0,64.0], [126.0,64.0], 3.0, [1.0;4]);
        o.line([66.0,64.0], [127.0,64.0], 2.0, [1.0;4]);
        let mut tiles = Tiles::default();
        tiles.cover((1920,1080), &o.strokes);
        assert_eq!(tiles.rects.len(), 6);
        tiles.cover((65,32), &o.strokes);
        assert!(tiles.rects.is_empty());
    }

    #[test]
    fn places_mean_the_same_on_every_display() {
        for size in [(1920, 1080), (3840, 2160), (2560, 1664)] {
            let mut o = Overlay::new(size);
            o.line([0.0, HEIGHT], [o.width, HEIGHT], 2.0, [1.0; 4]);
            let s = o.strokes[0];
            assert!((s.ends[2] - size.0 as f32).abs() < 0.01 && (s.ends[1] - size.1 as f32).abs() < 0.01);
        }
    }

    #[test]
    fn text_keeps_to_its_side() {
        let mut o = Overlay::new((1920, 1080));
        o.figures("400 KT", [900.0, 500.0], Align::Right, 30.0, [1.0; 4]);
        assert!(!o.is_empty() && o.strokes.iter().all(|s| s.ends[0] <= 900.1 && s.ends[2] <= 900.1));
        // A line of the typeface ends its ink there too: its cells may reach a few texels past it, and no more.
        let face = shipped_typeface();
        o.text("400 KT", [900.0, 500.0], Align::Right, 30.0, [1.0; 4]);
        let texel = 30.0 / face.cap as f32 * UNIT / face.em as f32 * o.scale;
        assert!(o.labels()[0].1[2] <= 900.1 && o.strokes.iter().all(|s| s.ends[2] <= 900.1 + (face.spread + 1.0) * texel));
    }

    #[test]
    fn lens_preserves_bounds_and_does_not_get_an_opaque_underlay() {
        let mut o = Overlay::new((1920,1080));
        o.lens([12.,12.],[220.,60.],60.,[0.5;4]);
        o.shade_since(0,[0.,0.,0.,0.9]);
        assert_eq!(o.bounds(),[12.,12.,232.,72.]);
        assert_eq!(o.strokes.len(),1);
        assert_eq!(o.strokes[0].corner,-30.);
    }

    #[test]
    fn projected_digits_and_word_bounds_follow_the_same_rays() {
        let warp = |[x,y]: [f32;2]| {
            let z = 1.0+(x-900.0)*0.0007;
            [700.0+(x-900.0)/z,440.0+(y-500.0)/z]
        };
        for size in [(852,393),(1440,900),(1920,1080)] {
            let mut normal = Overlay::new(size);
            let mut tilted = Overlay::new(size);
            normal.figures("416", [900.0,510.0], Align::Middle,20.0,[1.0;4]);
            tilted.text_on_plane("416",[900.0,500.0],20.0,[1.0;4],warp);
            let [l,t,r,b] = tilted.text_bounds();
            assert_eq!(normal.mark(),tilted.mark());
            assert!(tilted.mark()>5 && tilted.smallest_text()<20.0*tilted.scale);
            for (a,d) in normal.strokes.iter().zip(&tilted.strokes) {
                for i in [0,2] {
                    let [x,y] = warp([a.ends[i]/normal.scale,a.ends[i+1]/normal.scale]).map(|v| v*normal.scale);
                    assert!((x-d.ends[i]).hypot(y-d.ends[i+1])<0.001);
                    assert!(x>=l-0.001 && y>=t-0.001 && x<=r+0.001 && y<=b+0.001);
                }
            }
        }
    }

    /// The typeface as the game ships it, built in.
    pub(crate) fn shipped_typeface() -> &'static typeface::Face {
        typeface::face().expect("the typeface as it was baked")
    }

    #[test]
    fn a_letter_is_one_stroke_and_fewer_than_the_lines_it_takes() {
        let face = shipped_typeface();
        let line = "HAMBURGEFONTSIV 0123 ÀÉÎÕ";
        let wanted: usize = line.chars().filter(|c| face.draws(*c)).map(|c| 1 + usize::from(face.mark(c).is_some())).sum();
        let heights = [9.0, 14.0, 24.0, 60.0, 200.0];
        for size in [(1280, 720), (1920, 1080), (3840, 2160)] {
            let mut o = Overlay::new(size);
            let mut lines = Overlay::new(size);
            for (i, height) in heights.into_iter().enumerate() {
                let at = [40.0, height + 20.0 + i as f32 * 260.0];
                o.text(line, at, Align::Left, height, [1.0; 4]);
                lines.figures(line, at, Align::Left, height, [1.0; 4]);
            }
            let (strokes, letters) = o.counted();
            assert_eq!((strokes, letters), (heights.len() * wanted, heights.len() * wanted), "{size:?}");
            assert!(letters < lines.counted().0, "{size:?}: {letters} letters against {} lines", lines.counted().0);
            // Each letter's box is its cell; a capital is as tall as was asked for and stands on the line.
            let s = o.scale;
            let h = &face.glyphs[face.glyph('H').unwrap() as usize];
            for (i, (_, [left, top, right, bottom])) in o.labels().iter().enumerate() {
                let height = heights[i];
                assert!(((bottom - top) - height).abs() < 1e-4 && right > left, "{size:?} {height}");
                let unit = height / face.cap as f32 * s;
                let texel = unit * UNIT / face.em as f32;
                let past = (face.spread + 1.0) * texel;
                for stroke in &o.strokes[i * wanted..(i + 1) * wanted] {
                    let g = &face.glyphs[(stroke.corner - LETTER) as usize];
                    assert!((stroke.width - f32::from(g.high) * texel).abs() < 1e-3, "{size:?}: a cell {:?} is not as tall as it is drawn", g.code);
                    assert!((stroke.ends[2] - stroke.ends[0] - f32::from(g.wide) * texel).abs() < 1e-3);
                    assert!(stroke.ends[0] >= left * s - past && stroke.ends[2] <= right * s + past, "{size:?}: {} is outside its line", g.code);
                    // A mark stands over its letter, less than a capital above the line.
                    let above = if g.code >= 0x300 && g.code < 0x370 { height * s } else { 3.0 * past };
                    assert!(stroke.ends[1] >= top * s - above, "{size:?}: {} is above its line", g.code);
                }
                let first = &o.strokes[i * wanted];
                // Its cell holds the spread round the ink, less a texel where the bake rounded inwards.
                let (ink_top, ink_foot) = (first.ends[1] + face.spread * texel, first.ends[1] + f32::from(h.high) * texel - face.spread * texel);
                assert!((top * s - 1.5 * texel..=top * s + 1.5 * texel).contains(&ink_top) && (bottom * s - 1.5 * texel..=bottom * s + 1.5 * texel).contains(&ink_foot),
                    "{size:?} {height}: H's ink is {} over the top and {} under the line", ink_top - top * s, ink_foot - bottom * s);
            }
        }
    }

    #[test]
    fn a_button_is_a_round_key_and_by_place_it_is_the_four_as_they_lie() {
        let _ = shipped_typeface();
        for by_place in [false, true] {
            let mut o = Overlay::new((1920, 1080));
            o.by_place = by_place;
            let height = 30.0;
            o.text("Ⓐ RESUME", [100.0, 300.0], Align::Left, height, [1.0; 4]);
            // The space between the key and the word is as wide as any other, and a line still ends at its ink.
            let space = Overlay::text_width("A A", height) - Overlay::text_width("AA", height);
            let beside = |line: &str| Overlay::text_width(line, height) - BUTTON * height - Overlay::text_width("RESUME", height);
            for (line, spaces) in [("Ⓐ RESUME", 1.0), ("RESUME Ⓐ", 1.0), ("ⒶRESUME", 0.0), (" Ⓐ RESUME ", 1.0)] {
                assert!((beside(line) - spaces * space).abs() < 0.05, "{line:?}");
            }
            assert_eq!(o.labels()[0].0, "Ⓐ RESUME");
            // The key is round and full, inside the line's height and a little over, and it is drawn before its letter.
            let keys: Vec<&Stroke> = o.strokes.iter().filter(|s| !s.is_letter() && s.corner > 0.0).collect();
            assert!(!keys.is_empty());
            for key in &keys {
                assert!((key.corner * 2.0 - key.width).abs() < 1e-3 && (key.ends[2] - key.ends[0] - key.width).abs() < 1e-3, "round");
                // It stands a third of a capital above the line and a sixth below it: a key is bigger than a letter.
                assert!(key.ends[1] >= (300.0 - height * 1.151) * o.scale && key.ends[3] <= (300.0 + height * 0.151) * o.scale, "{key:?}");
            }
            let letters = o.strokes.iter().filter(|s| s.is_letter()).count();
            // By its letter: A on the key. By its place: no letter, and three keys that are not full.
            assert_eq!(letters, if by_place { 6 } else { 7 }, "{by_place}");
            assert_eq!(keys.len(), if by_place { 4 } else { 1 });
            if by_place {
                assert_eq!(keys.iter().filter(|k| k.color[3] > 0.5).count(), 1, "one is full");
            }
        }
    }

    #[test]
    fn on_a_light_key_cap_a_button_is_its_letter_as_tall_as_the_words() {
        let _ = shipped_typeface();
        let mut o = Overlay::new((1920, 1080));
        o.as_written("HOLD Ⓧ", [100.0, 300.0], Align::Left, 30.0, [0.02, 0.05, 0.08, 1.0]);
        assert!(o.strokes.iter().all(|s| s.is_letter()), "no white key on a white cap");
        let tall = |s: &Stroke| s.ends[3] - s.ends[1];
        let (first, last) = (&o.strokes[0], o.strokes.last().unwrap());
        assert!((tall(first) - tall(last)).abs() < 1.5 * o.scale, "{} {}", tall(first), tall(last));
    }

    #[test]
    fn the_line_helpers_leave_letters_as_they_are() {
        let _ = shipped_typeface();
        for size in [(1280, 720), (3840, 2160)] {
            let mut o = Overlay::new(size);
            let mut plain = Overlay::new(size);
            for target in [&mut o, &mut plain] {
                target.text("WORDS 24", [300.0, 200.0], Align::Middle, 24.0, [1.0; 4]);
            }
            o.line([0.0, 0.0], [900.0, 0.0], 2.0, [1.0; 4]);
            o.shade_since(0, [0.0, 0.0, 0.0, 0.8]);
            let line = o.mark() - 1; // the edge went in underneath everything
            o.clip_lines_since(line, [400.0, 100.0, 800.0, 300.0]);
            o.clear_disc_since(line, [100.0, 100.0], 2000.0, 2.0, 1);
            o.project_since(0, 0.5, |ink| ink[3]);
            // The letters come through whole: the same boxes and the same colour, and never as light.
            let kept: Vec<_> = o.strokes.iter().filter(|s| s.is_letter()).collect();
            assert_eq!(kept.len(), plain.strokes.len(), "{:?}", o.strokes.iter().map(|s| (s.corner, s.ends)).collect::<Vec<_>>());
            for (a, b) in kept.iter().zip(&plain.strokes) {
                assert_eq!((a.ends, a.width, a.corner, a.color), (b.ends, b.width, b.corner, b.color));
            }
            // The line is cut away by the disc and only its dark edge is left, dimmed.
            assert_eq!(o.mark(), plain.mark() + 1);
            assert_eq!((o.strokes[0].color[0], o.strokes[0].color[3]), (0.8, 0.8), "the edge is dimmed by its own darkness");
            let _ = o.digit_contrast([0.0, 0.0, 1.0, 1.0], 0.0);
        }
    }

    #[test]
    fn a_polygon_is_filled_and_stays_inside_its_corners() {
        for size in [(1280, 720), (1920, 1080)] {
            let mut o = Overlay::new(size);
            let [l, t, r, b] = [100.0, 100.0, 300.0, 200.0];
            o.polygon(&[[l, t], [r, t], [l, b]], [1.0; 4]); // its upright side on the left, its slanted side on the right
            let (top, bottom) = (t * o.scale, b * o.scale);
            let rows: Vec<(f32, f32, f32)> = o.strokes.iter().map(|s| (s.ends[1], s.ends[0], s.ends[2])).collect();
            // A row for every pixel row, each from the slanted side to the upright one, and none outside.
            assert_eq!(rows.len(), (bottom - top) as usize, "{size:?}");
            for (y, from, to) in rows {
                assert!((from - l * o.scale).abs() < 1e-3 && y > top && y < bottom, "{y}: from {from}");
                let side = r * o.scale - (y - top) / (bottom - top) * (r - l) * o.scale;
                assert!((to - side).abs() <= 0.5 * o.scale + 1e-3, "{y}: {to} against {side}");
            }
            let [bl, bt, br, bb] = o.bounds();
            assert!(bl >= l * o.scale - 0.6 && bt >= top - 0.6 && br <= r * o.scale + 0.6 && bb <= bottom + 0.6);
        }
    }

    #[test]
    fn an_edge_goes_underneath() {
        let mut o = Overlay::new((1920, 1080));
        o.line([0.0, 0.0], [9.0, 0.0], 2.0, [1.0; 4]);
        o.shade_since(0, [0.0, 0.0, 0.0, 0.5]);
        assert_eq!(o.strokes.len(), 2);
        assert!(o.strokes[0].width > o.strokes[1].width && o.strokes[0].color[0] == 0.0);
    }

    #[test]
    fn a_clear_disc_includes_the_caps_and_ink_under_a_whole_corner() {
        for size in [(852,393), (1366,768), (1920,1080), (3840,2160)] {
            let mut o = Overlay::new(size);
            let mut line = |a,b| o.line(a,b,4.0,[1.0;4]);
            line([0.0,0.0],[200.0,200.0]); // earlier symbol
            line([80.0,100.0],[120.0,100.0]); // both ends outside
            line([80.0,100.0],[80.0,125.0]);
            line([130.0,80.0],[130.0,105.0]); // clear pair
            line([130.0,80.0],[160.0,80.0]);
            line([87.0,100.0],[87.0,100.0]); // only the outline reaches the disc
            line([87.0,80.0],[80.0,80.0]);
            let before = o.strokes.clone();
            o.clear_disc_since(1,[100.0,100.0],10.0,o.edge_width(3.0),2);
            assert_eq!(o.strokes, [before[0],before[3],before[4]]);
        }
    }

    #[test]
    fn artwork_keeps_only_projected_strokes_in_pixel_units() {
        let mut o = Overlay::new((960,540));
        let line = |o: &mut Overlay| o.line([20.0,10.0],[40.0,50.0],3.0,[1.0,1.0,1.0,0.5]);
        line(&mut o);
        assert_eq!(o.projected_lines().count(),0);
        line(&mut o);
        o.panel([5.0,5.0],[50.0,50.0],3.0,[1.0;4]);
        o.project_since(1,0.6,|_| 0.25);
        line(&mut o);
        assert_eq!(o.projected_lines().collect::<Vec<_>>(),[([10.0,5.0,20.0,25.0],1.5,0.125)]);
    }

    #[test]
    fn a_combiner_cuts_crossing_lines_and_keeps_earlier_strokes() {
        let mut o = Overlay::new((1920,1080));
        let ink = [1.0;4];
        o.line([0.0,0.0],[10.0,0.0],2.0,ink);
        let from = o.mark();
        o.line([10.0,140.0],[230.0,140.0],4.0,ink);
        o.line([110.0,210.0],[110.0,20.0],4.0,ink);
        o.line([90.0,130.0],[90.0,170.0],4.0,ink);
        o.clip_lines_since(from,[100.0,100.0,200.0,200.0]);
        assert_eq!(o.mark(),3);
        assert_eq!(o.strokes[0].ends,[0.0,0.0,10.0,0.0]);
        assert_eq!(o.strokes[1].ends,[102.0,140.0,198.0,140.0]);
        assert_eq!(o.strokes[2].ends,[110.0,198.0,110.0,102.0]);
    }
}
