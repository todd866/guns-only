//! The one card every page is drawn on: dark glass, white key caps, and gold for the one thing that is lit. A page
//! does not tint anything for itself. See [`card`], [`row`], [`cap`] and [`icon`].
//!
//! How dark the glass is has a test: white words on it read at 4.5 to 1 or better over fresh snow in the sun and
//! over the sun's glitter on water, by what the glass's shader lets through. [`through`] is the shader's sum in
// Rust: change the two together.

use guns_core::math::{TAU, sin_cos};
use guns_render::overlay::{Align, Ink, Overlay};

/// What is lit: the one row to choose, the one thing that is next.
pub const GOLD: Ink = [0.96, 0.78, 0.28, 1.0];
/// Words on a lit row, and on a key cap.
pub const DARK: Ink = [0.02, 0.05, 0.08, 1.0];
/// Words on the card.
pub const WHITE: Ink = [0.97, 0.98, 1.0, 1.0];
/// A white key cap.
pub const KEY: Ink = [0.93, 0.94, 0.96, 1.0];

/// The card: a dark blue-black glass, about 0.86 opaque. Its shader draws it flat, the same from top to bottom, with a
/// hairline of a fifth of white round it and corners of 16.
const GLASS: Ink = [0.010, 0.018, 0.034, 0.86];

/// How much of what is behind a page is left when the page covers the middle of the picture.
const BEHIND: f32 = 1.0 / 3.0;

/// The brightness (linear light) of the brightest thing behind a card: snow in the sun, and the sun's glitter on
/// water, which the film brings to white.
pub const BRIGHTEST: f32 = 1.0;

fn light([r, g, b, _]: Ink) -> f32 {
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// The round instrument at the foot of the picture for whoever drives anything: how fast, on glass that shows the road.
pub struct Dial<'a> {
    pub number: &'a str,
    pub unit: &'a str,
    /// How tall the unit is.
    pub small: f32,
    /// Over the number, in gold: how high, or which way.
    pub above: Option<&'a str>,
    /// How much of the rim is lit, 0..1.
    pub share: f64,
}

/// Draws it round `middle`, 206 across at a scale of one.
pub fn dial(o: &mut Overlay, [x, y]: [f32; 2], k: f32, d: &Dial) {
    const AMBER: Ink = [0.96, 0.62, 0.18, 0.95];
    o.lens([x - 103.0 * k, y - 103.0 * k], [206.0 * k; 2], 103.0 * k, [0.008, 0.018, 0.033, 0.56]);
    let share = d.share.clamp(0.0, 1.0);
    let rim = |a: f64| {
        let (s, c) = sin_cos(a);
        [x + 96.0 * k * c as f32, y + 96.0 * k * s as f32]
    };
    for i in 0..39 {
        let a = 2.38 + f64::from(i) * 0.119;
        let ink = if f64::from(i) / 39.0 >= share { [0.85, 0.9, 0.93, 0.36] } else if i > 31 { AMBER } else { WHITE };
        o.line(rim(a), rim(a + 0.098), 5.0 * k, ink);
    }
    o.figures(d.number, [x, y + 18.0 * k], Align::Middle, 54.0 * k, WHITE);
    o.figures(d.unit, [x, y + 48.0 * k], Align::Middle, d.small, WHITE);
    if let Some(above) = d.above {
        o.figures(above, [x, y - 48.0 * k], Align::Middle, 17.0 * k, GOLD);
    }
}

/// What the card lets through where words stand, as brightness, over a picture whose brightness is `behind`: it is
/// what the glass's shader draws away from its hairline.
pub fn through(behind: f32) -> f32 {
    (1.0 - GLASS[3]) * behind + GLASS[3] * light(GLASS)
}

/// White words on the card over a picture of brightness `behind`: how many times brighter they are.
pub fn contrast(behind: f32) -> f32 {
    (light(WHITE) + 0.05) / (through(behind) + 0.05)
}

/// A page that covers the middle of the picture: what is behind it is left a third as bright.
pub fn dim(o: &mut Overlay) {
    o.panel([0.0, 0.0], [o.width, guns_render::overlay::HEIGHT], 0.0, [0.0, 0.0, 0.0, 1.0 - BEHIND]);
}

/// A card: dark glass with rounded corners, from its top left corner. Words on it are [`WHITE`], and read.
pub fn card(o: &mut Overlay, at: [f32; 2], size: [f32; 2]) {
    glass(o, at, size, 1.0);
}

/// The same at `alpha` of its strength: for a picture that is going away.
pub fn glass(o: &mut Overlay, at: [f32; 2], size: [f32; 2], alpha: f32) {
    o.lens(at, size, 16.0, [GLASS[0], GLASS[1], GLASS[2], GLASS[3] * alpha]);
}

/// How far the middle of a line's letters is from the middle of the row it stands in, on an overlay: 0 when there is no row.
/// A page keeps it within a unit: [`middle`] gives where its words stand.
pub fn off_middle(o: &Overlay, label: &[f32; 4]) -> f32 {
    let Some([_, t, _, b]) = row_of(o, *label) else { return 0.0 };
    ((label[1] + label[3]) * 0.5 - (t + b) * 0.5).abs()
}

/// Whether a line of words stands in a row: see [`off_middle`].
pub fn in_row(o: &Overlay, label: &[f32; 4]) -> bool {
    row_of(o, *label).is_some()
}

/// A pill: the card's glass as a round label, for a name on a map.
pub fn pill(o: &mut Overlay, at: [f32; 2], size: [f32; 2]) {
    o.lens(at, size, size[0].min(size[1]) * 0.5, GLASS);
}

/// A key and its action travel together. An empty key is a touch target.
pub fn keys(o: &mut Overlay, mid: f32, y: f32, max: f32, k: f32, all: &[(&str, &str)]) {
    if all.is_empty() || max <= 0.0 { return; }
    // These pages read the side the finger pressed, even when only one action remains.
    if all.iter().any(|(on,_)| matches!(*on,"TAP LEFT" | "TAP RIGHT")) {
        for &(on,word) in all {
            let side = if on == "TAP RIGHT" { 1. } else { -1. };
            keys(o,mid+side*max*0.25,y,max*0.5-8.,k,&[("",word)]);
        }
        return;
    }
    fn key(on: &str) -> &str { match on {
        "LEFT STICK" | "RIGHT STICK" => "STICK",
        "MIDDLE" => "RING",
        "Ⓐ" => "A", "Ⓑ" => "B", "Ⓧ" => "X", "Ⓨ" => "Y",
        "TAP" => "",
        other => other,
    } }
    let span = |on: &str, word: &str| {
        let cap = if key(on).is_empty() { 0.0 } else { cap_width(key(on), 1.0) + 12.0 };
        cap + Overlay::text_width(word, 26.0) + 28.0
    };
    let width = all.iter().map(|&(on, word)| span(on, word)).sum::<f32>();
    let k = k.min(max / width);
    let mut x = mid - width * k * 0.5;
    card(o, [x, y - 28.0*k], [width*k, 56.0*k]);
    o.keep([x,y-28.*k,x+width*k,y+28.*k]);
    for &(on, word) in all {
        let next = x + span(on, word)*k;
        let on = key(on);
        x += 14.0*k;
        if on.is_empty() {
            touch(o, [x-10.0*k, y-24.0*k, next-4.0*k, y+24.0*k]);
        } else {
            x += cap(o, [x, y-20.0*k], k, on, true) + 12.0*k;
        }
        o.text(word, [x, y+13.0*k], Align::Left, 26.0*k, WHITE);
        x = next;
    }
}

/// Flight cues share a band below the scales. Leave occupied rows alone.
pub fn cue(o: &mut Overlay, words: &str, danger: bool, k: f32) {
    if words.is_empty() { return; }
    let mid = o.width*0.5;
    let room = o.width-48.;
    let size = (28.*k).min((room-32.)/Overlay::text_width(words,1.).max(1.));
    let half = Overlay::text_width(words,size)*0.5+16.;
    for y in [222., 286., 150.] {
        let area = [mid-half,y-size-6.,mid+half,y+size+6.];
        if !o.is_clear(area) { continue; }
        o.keep(area);
        cue_at(o,area,words,size,danger);
        break;
    }
}

/// Touch keeps the same target under the numbers as the input reader.
pub fn cue_at(o: &mut Overlay, [l,t,r,b]: [f32;4], words: &str, size: f32, danger: bool) {
    card(o,[l,t],[r-l,b-t]);
    let ink = if danger { crate::hud::AMBER } else { WHITE };
    o.text(words,[(l+r)*0.5,middle([l,t,r,b],size)],Align::Middle,size,ink);
}

/// A readout at a point in the world. Offer nearer points first.
pub fn reading(o: &mut Overlay, [x,y]: [f32;2], k: f32, word: &str, danger: bool) {
    let half = Overlay::text_width(word, 26.0*k)*0.5 + 14.0*k;
    let h = 22.0*k;
    let area = [x-half-4., y-h-4., x+half+4., y+h+4.];
    if area[0] < 0. || area[1] < 0. || area[2] > o.width || area[3] > 1080. || !o.is_clear(area) { return; }
    o.keep(area);
    pill(o, [x-half,y-h], [half*2.,h*2.]);
    o.text(word, [x,y+13.*k], Align::Middle, 26.*k, if danger { crate::hud::AMBER } else { WHITE });
}

/// The tick and cross tell the same story without colour.
pub fn fact(o: &mut Overlay, [left,y,width]: [f32;3], k: f32, words: &str, good: bool) {
    let p = |dx: f32, dy: f32| [left+(12.+dx)*k, y+dy*k];
    if good {
        o.line(p(-9.,0.), p(-3.,7.), 4.*k, crate::hud::GREEN);
        o.line(p(-3.,7.), p(10.,-8.), 4.*k, crate::hud::GREEN);
    } else {
        for d in [-8.,8.] { o.line(p(d,-8.), p(-d,8.), 4.*k, crate::hud::AMBER); }
    }
    let size = (26.*k).min((width-38.*k)/Overlay::text_width(words,1.).max(1.));
    o.text(words, [left+38.*k,y+size*0.5], Align::Left, size, WHITE);
}

/// The fill of a row on a phone, where a finger finds it: lighter than the card, so that it is a row of its own.
pub const FILL: Ink = [0.80, 0.86, 0.96, 0.11];

/// A row of a list on a card. The one that is lit is solid gold and its words are [`DARK`]; the others are plain on the
/// card and their words are [`WHITE`]. Gives the ink for the row's words.
pub fn row(o: &mut Overlay, [l, t, r, b]: [f32; 4], lit: bool) -> Ink {
    if lit {
        o.panel([l, t], [r - l, b - t], 10.0, GOLD);
        DARK
    } else {
        WHITE
    }
}

/// A row a finger touches on a phone: its own lighter fill on the card. On a phone every row that can be touched is
/// drawn with it, at least [`FINGER`] points high, with a gap between rows.
pub fn touch(o: &mut Overlay, [l, t, r, b]: [f32; 4]) {
    o.panel([l, t], [r - l, b - t], 10.0, FILL);
}

/// How high a row that a finger touches is at least, in points.
pub const FINGER: f32 = 44.0;

/// Where a line of words stands so that the middle of its letters is the middle of the row: the row from its top to
/// its bottom, and the size of its capitals. [`Overlay::text`] sets words standing on what this gives.
pub fn middle([_, t, _, b]: [f32; 4], size: f32) -> f32 {
    (t + b + size) * 0.5
}

/// The row a line of words stands in, if there is one: the smallest drawn box with corners, no taller than a row, that
/// holds its middle. A card is not a row.
fn row_of(o: &Overlay, [l, t, r, b]: [f32; 4]) -> Option<[f32; 4]> {
    let (x, y) = (0.5 * (l + r), 0.5 * (t + b));
    let mut best: Option<[f32; 4]> = None;
    for ([a, c, p, d], _) in o.panels() {
        let small = (p - a) * (d - c);
        if d - c <= A_ROW && a < x && p > x && c < y && d > y && // Of two the same size, the one drawn last is on top: a cap over its own shadow.
            best.is_none_or(|q| small <= (q[2] - q[0]) * (q[3] - q[1]) * 1.001) {
            best = Some([a, c, p, d]);
        }
    }
    best
}

/// How tall a row is at the most, in the units of the page.
const A_ROW: f32 = 100.0;

fn arrow(o: &mut Overlay, [x, y]: [f32; 2], k: f32, [dx, dy]: [f32; 2], ink: Ink) {
    let tip = [x + dx * 8.0 * k, y + dy * 8.0 * k];
    for side in [-1.0, 1.0] {
        o.line([tip[0] - dx * 11.0 * k + dy * 6.5 * k * side, tip[1] - dy * 11.0 * k + dx * 6.5 * k * side], tip, 2.6 * k, ink);
    }
    o.line([x - dx * 7.0 * k, y - dy * 7.0 * k], tip, 2.6 * k, ink);
}

/// How wide a cap is for what is on it. One with an arrow or a stick drawn on it is square.
pub fn cap_width(on: &str, k: f32) -> f32 {
    if matches!(on, "UP" | "DOWN" | "LEFT" | "RIGHT" | "STICK" | "RING" | "SLIDE") {
        return 42.0 * k;
    }
    Overlay::as_written_width(on, 20.0 * k) + 18.0 * k
}

/// A key cap: a light key with what is on it, and nothing under it. It is drawn from its top left corner. What is on
/// it keeps its capitals.
pub fn cap(o: &mut Overlay, at: [f32; 2], k: f32, on: &str, cross: bool) -> f32 {
    cap_faded(o, at, k, on, cross, 1.0)
}

/// The same, at `alpha` of its strength: for a picture that is going away.
pub fn cap_faded(o: &mut Overlay, [x, y]: [f32; 2], k: f32, on: &str, cross: bool, alpha: f32) -> f32 {
    let wide = cap_width(on, k);
    let solid = |ink: Ink| [ink[0], ink[1], ink[2], ink[3] * alpha];
    o.panel([x, y + 3.0 * k], [wide, 40.0 * k], 8.0 * k, solid([0.0, 0.02, 0.03, 0.6]));
    o.panel([x, y], [wide, 40.0 * k], 8.0 * k, solid(KEY));
    match (on, cross) {
        ("UP", true) => arrow(o, [x + wide * 0.5, y + 20.0 * k], k, [0.0, -1.0], solid(DARK)),
        ("DOWN", true) => arrow(o, [x + wide * 0.5, y + 20.0 * k], k, [0.0, 1.0], solid(DARK)),
        ("LEFT", true) => arrow(o, [x + wide * 0.5, y + 20.0 * k], k, [-1.0, 0.0], solid(DARK)),
        ("RIGHT", true) => arrow(o, [x + wide * 0.5, y + 20.0 * k], k, [1.0, 0.0], solid(DARK)),
        // What steers: a stick pushed up, the ring of a remote, and a thumb that slides.
        ("STICK", _) => {
            o.ring([x + wide * 0.5, y + 20.0 * k], 10.0 * k, 2.6 * k, solid(DARK));
            disc(o, [x + wide * 0.5, y + 17.0 * k], 4.0 * k, solid(DARK));
        }
        ("RING", _) => o.ring([x + wide * 0.5, y + 20.0 * k], 10.0 * k, 3.2 * k, solid(DARK)),
        ("SLIDE", _) => {
            o.line([x + 11.0 * k, y + 20.0 * k], [x + wide - 11.0 * k, y + 20.0 * k], 2.6 * k, solid(DARK));
            arrow(o, [x + 11.0 * k, y + 20.0 * k], k, [-1.0, 0.0], solid(DARK));
            arrow(o, [x + wide - 11.0 * k, y + 20.0 * k], k, [1.0, 0.0], solid(DARK));
        }
        _ => o.as_written(on, [x + wide * 0.5, middle([0.0, y, 0.0, y + 40.0 * k], 20.0 * k)], Align::Middle, 20.0 * k, DARK),
    }
    wide
}

/// A picture that stands for a thing, drawn filled, in a square. Each is known without a word beside it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Icon {
    Resume,
    Restart,
    MapPin,
    Jet,
    Helicopter,
    Car,
    Plough,
    Snowmobile,
    GoldStar,
    Flag,
    Skis,
    Boat,
    Rocket,
    People,
    Settings,
    Speaker,
    Sun,
    Snow,
    Back,
    Mail,
    Picture,
    Eye,
    Wheel,
    Kart,
    City,
    Lake,
    Lights,
    Rocks,
    Jump,
    Quad,
}

/// The smallest an icon is, in the units of the page.
pub const LEAST: f32 = 24.0;

fn disc(o: &mut Overlay, [x, y]: [f32; 2], r: f32, ink: Ink) {
    o.panel([x - r, y - r], [2.0 * r, 2.0 * r], r, ink);
}

/// The way `deg` points on the page: 0 is up, and clockwise.
fn way(deg: f32) -> [f32; 2] {
    let (sin, cos) = sin_cos(f64::from(deg) * TAU / 360.0);
    [sin as f32, -cos as f32]
}

/// A ring round the middle of the square whose top left is `at`: its radius and its thickness, each of the icon's
/// side, then the degrees it starts at and how far it goes round.
fn arc(o: &mut Overlay, at: [f32; 2], size: f32, ring: [f32; 2], from: f32, by: f32, ink: Ink) {
    let point = |deg: f32| [at[0] + size * (0.5 + ring[0] * way(deg)[0]), at[1] + size * (0.5 + ring[0] * way(deg)[1])];
    for i in 0..24 {
        let a = from + by * i as f32 / 24.0;
        o.line(point(a), point(a + by / 24.0), ring[1] * size, ink);
    }
}

/// Draw the icon in the square whose top left is `at` and whose side is `size`, never less than [`LEAST`].
pub fn icon(o: &mut Overlay, which: Icon, [x, y]: [f32; 2], size: f32, ink: Ink) -> f32 {
    let size = size.max(LEAST);
    // Everything below is in a square from (0, 0) to (1, 1).
    let p = |[u, v]: [f32; 2]| [x + u * size, y + v * size];
    let shape = |o: &mut Overlay, points: &[[f32; 2]]| o.polygon(&points.iter().map(|q| p(*q)).collect::<Vec<_>>(), ink);
    let bar = |o: &mut Overlay, a: [f32; 2], b: [f32; 2], wide: f32| o.line(p(a), p(b), wide * size, ink);
    let (thin, thick) = (0.09, 0.14);
    match which {
        Icon::Resume => shape(o, &[[0.2, 0.08], [0.92, 0.5], [0.2, 0.92]]),
        Icon::Restart => {
            arc(o, [x, y], size, [0.34, thin], 30.0, 300.0, ink);
            shape(o, &[[0.585, 0.353], [0.755, 0.059], [0.843, 0.306]]);
        }
        Icon::MapPin => {
            disc(o, p([0.5, 0.36]), size * 0.3, ink);
            shape(o, &[[0.22, 0.42], [0.78, 0.42], [0.5, 0.96]]);
            disc(o, p([0.5, 0.36]), size * 0.11, DARK);
        }
        Icon::Jet => shape(o, &[[0.5, 0.04], [0.6, 0.4], [0.96, 0.56], [0.96, 0.68], [0.6, 0.62], [0.56, 0.84], [0.68, 0.94], [0.32, 0.94], [0.44, 0.84], [0.4, 0.62], [0.04, 0.68], [0.04, 0.56], [0.4, 0.4]]),
        Icon::Helicopter => {
            shape(o, &[[0.06, 0.48], [0.16, 0.36], [0.4, 0.3], [0.54, 0.34], [0.6, 0.44], [0.6, 0.6], [0.5, 0.7], [0.2, 0.7], [0.06, 0.6]]);
            bar(o, [0.56, 0.46], [0.94, 0.46], thin);
            shape(o, &[[0.86, 0.46], [0.98, 0.26], [0.98, 0.5]]);
            bar(o, [0.04, 0.18], [0.96, 0.18], thin);
            bar(o, [0.36, 0.18], [0.36, 0.34], thin);
            bar(o, [0.14, 0.7], [0.14, 0.82], thin);
            bar(o, [0.52, 0.7], [0.52, 0.82], thin);
            bar(o, [0.06, 0.82], [0.6, 0.82], thin);
        }
        Icon::Car => {
            shape(o, &[[0.04, 0.56], [0.2, 0.52], [0.32, 0.3], [0.68, 0.3], [0.8, 0.52], [0.96, 0.58], [0.96, 0.72], [0.04, 0.72]]);
            disc(o, p([0.26, 0.74]), size * 0.12, ink);
            disc(o, p([0.74, 0.74]), size * 0.12, ink);
            shape(o, &[[0.37, 0.34], [0.48, 0.34], [0.48, 0.5], [0.31, 0.5]]);
            shape(o, &[[0.52, 0.34], [0.63, 0.34], [0.69, 0.5], [0.52, 0.5]]);
        }
        Icon::GoldStar => {
            let tip=|i:usize| {
                let r=if i.is_multiple_of(2) {0.49}else{0.21};
                let d=way(i as f32*36.);
                [0.5+r*d[0],0.5+r*d[1]]
            };
            for i in 0..10 { shape(o,&[[0.5,0.5],tip(i),tip(i+1)]); }
        }
        Icon::Snowmobile => {
            shape(o,&[[0.04,0.52],[0.44,0.52],[0.65,0.37],[0.86,0.62],[0.09,0.63]]);
            bar(o,[0.13,0.73],[0.46,0.73],0.13);
            bar(o,[0.55,0.8],[0.88,0.8],thin);
            bar(o,[0.88,0.8],[0.97,0.69],thin);
            bar(o,[0.68,0.59],[0.75,0.8],thin);
            bar(o,[0.29,0.51],[0.4,0.31],0.15);
            bar(o,[0.4,0.31],[0.6,0.41],thin);
            disc(o,p([0.45,0.16]),size*0.105,ink);
        }
        Icon::Plough => {
            shape(o,&[[0.03,0.35],[0.37,0.35],[0.37,0.66],[0.09,0.66]]);
            shape(o,&[[0.41,0.23],[0.64,0.23],[0.71,0.66],[0.41,0.66]]);
            disc(o,p([0.21,0.74]),size*0.11,ink);
            disc(o,p([0.56,0.74]),size*0.11,ink);
            disc(o,p([0.51,0.14]),size*0.06,ink);
            bar(o,[0.78,0.47],[0.79,0.7],thin);
            bar(o,[0.79,0.7],[0.95,0.82],thin);
        }
        Icon::Flag => {
            bar(o, [0.22, 0.06], [0.22, 0.96], thick);
            shape(o, &[[0.3, 0.1], [0.9, 0.1], [0.76, 0.32], [0.9, 0.54], [0.3, 0.54]]);
        }
        Icon::Skis => {
            // Somebody going down a slope: the ski, the legs bent over it, the back, and the pole behind.
            disc(o, p([0.68, 0.17]), size * 0.11, ink);
            bar(o, [0.58, 0.36], [0.38, 0.55], 0.17);
            bar(o, [0.38, 0.57], [0.62, 0.65], 0.13);
            bar(o, [0.62, 0.65], [0.5, 0.82], 0.11);
            bar(o, [0.6, 0.38], [0.84, 0.48], 0.09);
            bar(o, [0.84, 0.48], [0.1, 0.5], 0.045);
            bar(o, [0.1, 0.72], [0.84, 0.95], 0.08);
            bar(o, [0.84, 0.95], [0.95, 0.89], 0.08);
        }
        Icon::Boat => {
            shape(o, &[[0.06, 0.66], [0.94, 0.66], [0.78, 0.9], [0.22, 0.9]]);
            bar(o, [0.5, 0.06], [0.5, 0.66], thin);
            shape(o, &[[0.54, 0.1], [0.54, 0.6], [0.94, 0.6]]);
            shape(o, &[[0.46, 0.2], [0.46, 0.6], [0.12, 0.6]]);
        }
        Icon::Rocket => {
            shape(o, &[[0.5, 0.02], [0.64, 0.3], [0.64, 0.72], [0.36, 0.72], [0.36, 0.3]]);
            shape(o, &[[0.36, 0.46], [0.14, 0.8], [0.36, 0.76]]);
            shape(o, &[[0.64, 0.46], [0.86, 0.8], [0.64, 0.76]]);
            shape(o, &[[0.4, 0.78], [0.6, 0.78], [0.5, 0.98]]);
            disc(o, p([0.5, 0.36]), size * 0.08, DARK);
        }
        Icon::People => {
            disc(o, p([0.3, 0.22]), size * 0.15, ink);
            o.panel(p([0.08, 0.4]), [size * 0.44, size * 0.54], size * 0.18, ink);
            disc(o, p([0.7, 0.26]), size * 0.13, ink);
            o.panel(p([0.52, 0.44]), [size * 0.4, size * 0.5], size * 0.17, ink);
        }
        Icon::Settings => {
            arc(o, [x, y], size, [0.3, thick], 0.0, 360.0, ink);
            for i in 0..8 {
                let d = way(45.0 * i as f32);
                bar(o, [0.5 + 0.3 * d[0], 0.5 + 0.3 * d[1]], [0.5 + 0.47 * d[0], 0.5 + 0.47 * d[1]], thick);
            }
        }
        Icon::Speaker => {
            shape(o, &[[0.06, 0.36], [0.3, 0.36], [0.56, 0.12], [0.56, 0.88], [0.3, 0.64], [0.06, 0.64]]);
            // Its sound spreads from the cone's middle, which is a fifth of the way along the square.
            arc(o, [x - size * 0.2, y], size, [0.45, thin], 45.0, 90.0, ink);
            arc(o, [x - size * 0.2, y], size, [0.68, thin], 45.0, 90.0, ink);
        }
        Icon::Sun => {
            disc(o, p([0.5, 0.5]), size * 0.22, ink);
            for i in 0..8 {
                let d = way(45.0 * i as f32);
                bar(o, [0.5 + 0.33 * d[0], 0.5 + 0.33 * d[1]], [0.5 + 0.47 * d[0], 0.5 + 0.47 * d[1]], thick);
            }
        }
        Icon::Snow => {
            for deg in [0.0, 60.0, 120.0] {
                let d = way(deg);
                bar(o, [0.5 - 0.44 * d[0], 0.5 - 0.44 * d[1]], [0.5 + 0.44 * d[0], 0.5 + 0.44 * d[1]], thick);
            }
        }
        Icon::Back => {
            bar(o, [0.9, 0.5], [0.2, 0.5], thick);
            shape(o, &[[0.06, 0.5], [0.46, 0.12], [0.46, 0.88]]);
        }
        Icon::Mail => {
            for (a, b) in [([0.08, 0.22], [0.92, 0.22]), ([0.92, 0.22], [0.92, 0.8]), ([0.92, 0.8], [0.08, 0.8]), ([0.08, 0.8], [0.08, 0.22]), ([0.08, 0.24], [0.5, 0.6]), ([0.92, 0.24], [0.5, 0.6])] {
                bar(o, a, b, thick);
            }
        }
        Icon::Picture => {
            for (a, b) in [([0.08, 0.16], [0.92, 0.16]), ([0.92, 0.16], [0.92, 0.86]), ([0.92, 0.86], [0.08, 0.86]), ([0.08, 0.86], [0.08, 0.16])] {
                bar(o, a, b, thick);
            }
            disc(o, p([0.32, 0.4]), size * 0.09, ink);
            shape(o, &[[0.46, 0.8], [0.88, 0.8], [0.67, 0.5]]);
            shape(o, &[[0.12, 0.8], [0.4, 0.8], [0.26, 0.64]]);
        }
        Icon::Eye => {
            // Two arcs, lid and foot, from the inner corner to the outer.
            let mut lid = Vec::new();
            let mut foot = Vec::new();
            for i in 0..=16 {
                let (x, up) = (0.05 + 0.9 * i as f32 / 16.0, 0.3 * sin_cos(f64::from(i) * TAU / 32.0).0 as f32);
                lid.push([x, 0.5 - up]);
                foot.push([x, 0.5 + up]);
            }
            foot.reverse();
            lid.extend(foot);
            shape(o, &lid);
            disc(o, p([0.5, 0.5]), size * 0.16, DARK);
        }
        Icon::City => {
            for (u,top) in [(0.23,0.42),(0.5,0.12),(0.77,0.29)] {
                bar(o,[u,top],[u,0.79],0.19);
            }
            bar(o,[0.09,0.82],[0.91,0.82],thin);
        }
        Icon::Lake => {
            shape(o,&[[0.05,0.54],[0.34,0.12],[0.55,0.42],[0.7,0.24],[0.95,0.54]]);
            for v in [0.66,0.84] {
                for u in [0.12,0.5] {
                    bar(o,[u,v],[u+0.19,v+0.05],thin);
                    bar(o,[u+0.19,v+0.05],[u+0.38,v],thin);
                }
            }
        }
        Icon::Lights => {
            // What counts two cars down to a start: a post between two rows of lamps.
            bar(o,[0.5,0.1],[0.5,0.88],0.11);
            bar(o,[0.3,0.92],[0.7,0.92],0.11);
            for v in [0.17,0.44,0.71] {
                for u in [0.22,0.78] { disc(o,p([u,v]),size*0.135,ink); }
            }
        }
        Icon::Rocks => {
            // The board by the road, small: a truck on top of three rocks.
            shape(o,&[[0.05,0.34],[0.95,0.34],[0.95,0.53],[0.05,0.53]]);
            shape(o,&[[0.46,0.35],[0.5,0.1],[0.72,0.1],[0.82,0.35]]);
            for u in [0.23,0.77] { disc(o,p([u,0.58]),size*0.13,ink); }
            for u in [0.17,0.5,0.83] { shape(o,&[[u-0.16,0.95],[u,0.75],[u+0.16,0.95]]); }
        }
        Icon::Jump => {
            // A small car soaring off a ramp wedge.
            shape(o, &[[0.06, 0.90], [0.56, 0.90], [0.56, 0.62], [0.42, 0.62]]);
            shape(o, &[[0.30, 0.50], [0.90, 0.32], [0.94, 0.44], [0.34, 0.62]]);
            shape(o, &[[0.44, 0.46], [0.54, 0.26], [0.76, 0.20], [0.84, 0.34]]);
            disc(o, p([0.46, 0.60]), size * 0.085, ink);
            disc(o, p([0.82, 0.49]), size * 0.085, ink);
        }
        Icon::Kart => {
            for a in [0.21,0.79] { disc(o,p([a,0.68]),size*0.145,ink); }
            bar(o,[0.09,0.56],[0.92,0.56],thick);
            bar(o,[0.45,0.56],[0.34,0.33],thick);
            bar(o,[0.55,0.56],[0.71,0.32],thick);
            disc(o,p([0.32,0.21]),size*0.12,ink);
        }
        Icon::Quad => {
            // Small four-rotor drone: X arms, four rotor rings, central hub.
            bar(o, [0.24, 0.24], [0.76, 0.76], thick * 0.85);
            bar(o, [0.76, 0.24], [0.24, 0.76], thick * 0.85);
            for [cx, cy] in [[0.22, 0.22], [0.78, 0.22], [0.22, 0.78], [0.78, 0.78]] {
                arc(o, [x + (cx - 0.16) * size, y + (cy - 0.16) * size], size * 0.32, [0.40, thick * 0.75], 0.0, 360.0, ink);
            }
            disc(o, p([0.5, 0.5]), size * 0.12, ink);
        }
        Icon::Wheel => {
            arc(o, [x, y], size, [0.36, thick], 0.0, 360.0, ink);
            for deg in [0.0, 120.0, 240.0] {
                let d = way(deg);
                bar(o, [0.5 + 0.12 * d[0], 0.5 + 0.12 * d[1]], [0.5 + 0.34 * d[0], 0.5 + 0.34 * d[1]], thick);
            }
            disc(o, p([0.5, 0.5]), size * 0.12, ink);
        }
    }
    size
}

/// Four seconds over the road. Leave the car and horizon clear in either pane.
pub(crate) fn strip_time(o: &mut Overlay, [x,y]: [f32;2], k: f32, seconds: f64, best: bool) {
    let time = crate::words::strip_time(seconds);
    let size = 58.*k;
    let wide = Overlay::text_width(&time,size);
    let extra = if best { 86.*k } else { 0. };
    let half = (wide+extra)*0.5+30.*k;
    card(o,[x-half,y],[2.*half,116.*k]);
    o.text(&time,[x-extra*0.5,y+86.*k],Align::Middle,size,WHITE);
    if best {
        let star: [_;10] = std::array::from_fn(|i| {
            let (s,c) = sin_cos(i as f64*TAU/10.);
            let r = if i%2 == 0 { 37.*k } else { 17.*k };
            [x+wide*0.5+s as f32*r,y+57.*k-c as f32*r]
        });
        o.polygon(&star,GOLD);
    }
}

pub(crate) fn kart_place(o:&mut Overlay,[x,y]:[f32;2],k:f32,place:usize,lap:Option<usize>,gold:bool) {
    let size = if lap.is_some() { 68. } else { 90. }*k;
    card(o,[x,y],[if gold { 205. } else { 116. }*k,138.*k]);
    o.text(&crate::words::kart_place(place),[x+58.*k,y+108.*k],Align::Middle,size,WHITE);
    if let Some(lap)=lap {
        for i in 0..3 {
            disc(o,[x+(32.+26.*i as f32)*k,y+24.*k],7.*k,if i<=lap { GOLD } else { [1.,1.,1.,0.35] });
        }
    } else if gold {
        let star: [_;10] = std::array::from_fn(|i| {
            let (s,c) = sin_cos(i as f64*TAU/10.);
            let r = if i%2 == 0 { 41. } else { 19. };
            [x+(148.+s as f32*r)*k,y+(69.-c as f32*r)*k]
        });
        o.polygon(&star,GOLD);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Snow in the sun is the brightest thing there is behind a card, and the glitter on water as bright again.
    #[test]
    fn only_the_nearest_readout_survives_and_touch_actions_keep_their_side() {
        for display in [(1920,1080),(844,390),(390,844)] {
            let mut o = Overlay::new(display);
            let mid = o.width*0.5;
            reading(&mut o,[mid,400.],1.,"8 FT",true);
            let mark = o.mark();
            reading(&mut o,[mid+12.,425.],1.,"12 FT",false);
            assert_eq!(mark,o.mark());
            for (on,side) in [("TAP LEFT",-1.),("TAP RIGHT",1.)] {
                let mut o = Overlay::new(display);
                keys(&mut o,mid,930.,2.*mid-40.,1.,&[(on,"BAR OFF")]);
                let [left,_,right,_] = o.bounds().map(|px| px*1080./display.1 as f32);
                assert!(left > 0. && right < o.width);
                assert!(if side < 0. { right < mid } else { left > mid });
            }
        }
    }

    #[test]
    fn white_words_read_on_the_card_over_snow_and_over_glitter() {
        assert!(contrast(BRIGHTEST) >= 4.5, "{} to 1", contrast(BRIGHTEST));
        assert!(contrast(BRIGHTEST * BEHIND) >= 4.5);
        // Dark words on the one row that is lit.
        assert!((light(GOLD) + 0.05) / (light(DARK) + 0.05) >= 4.5);
        // And on a key.
        assert!((light(KEY) + 0.05) / (light(DARK) + 0.05) >= 4.5);
    }

    #[test]
    fn the_card_is_glass_and_the_lit_row_is_gold_and_nothing_else_is_drawn() {
        let mut o = Overlay::new((1920, 1080));
        card(&mut o, [100.0, 100.0], [400.0, 200.0]);
        assert_eq!(o.counted().0, 1);
        assert!(o.bounds() == [100.0, 100.0, 500.0, 300.0]);
        let ink = row(&mut o, [120.0, 120.0, 480.0, 160.0], true);
        assert_eq!(ink, DARK);
        let ink = row(&mut o, [120.0, 170.0, 480.0, 210.0], false);
        assert_eq!((ink, o.counted().0), (WHITE, 2));
        touch(&mut o, [120.0, 220.0, 480.0, 270.0]);
        assert_eq!(o.panels().count(), 2, "the card is glass, and no box");
        dim(&mut o);
        assert_eq!(o.counted().0, 4);
    }

    /// Words stand in the middle of their row, on every page: what is drawn with [`middle`] is within one unit of it,
    /// at every size, and with or without a descender-free line beside it.
    #[test]
    fn words_stand_in_the_middle_of_their_row() {
        for size in [11.5, 20.0, 26.0, 40.0] {
            let mut o = Overlay::new((390, 844));
            let r = [40.0, 300.0, 500.0, 300.0 + 50.0 * 1080.0 / 844.0];
            let ink = row(&mut o, r, true);
            o.text("Back to the car", [r[0] + 16.0, middle(r, size)], Align::Left, size, ink);
            let (_, label) = o.labels()[0].clone();
            assert!(off_middle(&o, &label) <= 1.0, "{size}: {}", off_middle(&o, &label));
            // Set anywhere else, it is not.
            let mut o = Overlay::new((390, 844));
            row(&mut o, r, true);
            o.text("Back to the car", [r[0] + 16.0, middle(r, size) + 8.0], Align::Left, size, ink);
            let (_, label) = o.labels()[0].clone();
            assert!(off_middle(&o, &label) > 1.0, "{size}");
        }
    }

    #[test]
    fn every_icon_is_at_least_24_and_draws_something() {
        for which in [Icon::Resume, Icon::Restart, Icon::MapPin, Icon::Jet, Icon::Helicopter, Icon::Car, Icon::Flag, Icon::Skis, Icon::Boat, Icon::Rocket, Icon::People, Icon::Settings, Icon::Speaker, Icon::Sun, Icon::Snow, Icon::Back, Icon::Mail, Icon::Picture, Icon::Eye, Icon::Wheel, Icon::City, Icon::Lake, Icon::Lights, Icon::Rocks, Icon::Jump, Icon::Quad] {
            let mut o = Overlay::new((1920, 1080));
            let side = icon(&mut o, which, [100.0, 100.0], 10.0, WHITE);
            assert_eq!(side, LEAST, "{which:?}");
            // Round ends may stand a little past the square's side: no more than half a bar.
            let (over, side) = (0.07 * LEAST + 0.6, LEAST + 100.0);
            let [l, t, r, b] = o.bounds();
            assert!(!o.is_empty() && l >= 100.0 - over && t >= 100.0 - over && r <= side + over && b <= side + over, "{which:?}: {:?}", o.bounds());
        }
    }
}
