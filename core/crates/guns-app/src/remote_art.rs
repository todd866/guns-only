//! The remote as it is held, drawn. Its sizes are those of Apple's dimensional drawing of the third one, in millimetres, so
//! that the picture and the thing in the hand look alike: 136 by 35, a ring 31 across round a button of 17.5, and Back,
//! Play/Pause and Mute in the row nearest the player when the ring is on the left. Anything that can draw a line, a circle
//! and a box can draw it again: see docs/game/remote.md.

use crate::remote::End;
use guns_render::overlay::{Align, Ink, Overlay};

const LONG: f32 = 136.0;
const WIDE: f32 = 35.0;
/// Of the ring's middle, from the ring's end; and its radius and the button's.
const RING: [f32; 3] = [28.4, 15.5, 8.75];
/// Back, Play/Pause and Mute from the ring's end, how far from the middle line, and their radius.
const ROW: [f32; 3] = [51.4, 66.1, 80.9];
const ASIDE: f32 = 7.5;
const ROUND: f32 = 6.1;

const BODY: Ink = [0.10, 0.12, 0.16, 0.96];
const EDGE: Ink = [0.80, 0.86, 0.93, 0.75];
const QUIET: Ink = [0.80, 0.86, 0.93, 0.55];
const LIVE: Ink = [1.0, 0.72, 0.16, 1.0];

/// What to light on it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lit {
    /// Where the thumb goes on the ring, right and up as the player sees it.
    pub ring: Option<[f32; 2]>,
    pub middle: bool,
    pub play: bool,
    pub back: bool,
}

/// `at` is the middle of it, `k` the picture's units in a millimetre, and `turned` 1 when it is held for play and 0 upright. `s` is
/// how far down a thumb is, 0..1.
#[allow(clippy::too_many_arguments)]
pub fn draw(o: &mut Overlay, at: [f32; 2], k: f32, end: End, turned: f32, lit: &Lit, s: f32) {
    draw_faded(o, at, k, end, turned, lit, s, 1.0);
}

/// The same with `alpha` scaling every stroke, for an unobtrusive corner outline.
#[allow(clippy::too_many_arguments)]
pub fn draw_faded(o: &mut Overlay, at: [f32; 2], k: f32, end: End, turned: f32, lit: &Lit, s: f32, alpha: f32) {
    let fade = |c: Ink| [c[0], c[1], c[2], c[3] * alpha];
    let (body, edge, quiet_ink, live) = (fade(BODY), fade(EDGE), fade(QUIET), fade(LIVE));
    // Upright the ring is at the top. For play its end goes over to the left hand, or to the right.
    let way = if end == End::Left { -1.0 } else { 1.0 };
    let angle = f64::from(turned * way) * core::f64::consts::FRAC_PI_2;
    let (sin, cos) = (guns_core::math::sin(angle) as f32, guns_core::math::cos(angle) as f32);
    // From the remote's own right and up, from its middle.
    let to = |x: f32, y: f32| [at[0] + (x * cos + y * sin) * k, at[1] + (x * sin - y * cos) * k];
    // A box with round ends that may lie at any angle is a row of circles.
    let (half, r) = (LONG * 0.5, WIDE * 0.5);
    let disc = |o: &mut Overlay, p: [f32; 2], r: f32, ink: Ink| o.panel([p[0] - r, p[1] - r], [2.0 * r, 2.0 * r], r, ink);
    let slab = |o: &mut Overlay, r: f32, corner: f32, ink: Ink| {
        for x in [-1.0, 1.0] {
            for y in [-1.0, 1.0] {
                disc(o, to(x * (r - corner), y * (half - (WIDE * 0.5 - r) - corner)), corner * k, ink);
            }
        }
        let end = half - (WIDE * 0.5 - r);
        o.line(to(0.0, corner - end), to(0.0, end - corner), 2.0 * r * k, ink);
        o.line(to(0.0, -end), to(0.0, end), 2.0 * (r - corner) * k, ink);
    };
    slab(o, r, 6.0, edge);
    slab(o, r - 0.9, 5.2, body);
    let middle = to(0.0, half - RING[0]);
    o.ring(middle, RING[1] * k, 2.0, if lit.ring.is_some() { live } else { edge });
    o.ring(middle, RING[2] * k, 1.6, if lit.middle { live } else { quiet_ink });
    if lit.middle {
        disc(o, middle, RING[2] * k * (0.55 + 0.35 * s), live);
    }
    if let Some([x, y]) = lit.ring {
        let long = (x * x + y * y).sqrt();
        let out = (RING[1] + RING[2]) * 0.5 * k * if long > 0.0 { 1.0 / long } else { 0.0 };
        let p = [middle[0] + x * out, middle[1] - y * out];
        disc(o, p, (3.4 + 1.9 * s) * k, live);
    }
    for (i, from) in ROW.into_iter().enumerate() {
        let on = i == 0 && lit.back || i == 1 && lit.play;
        let p = to(-ASIDE, half - from);
        o.ring(p, ROUND * k, 1.6, if on { live } else { quiet_ink });
        if on {
            disc(o, p, ROUND * k * (0.6 + 0.35 * s), live);
        }
    }
    // Volume, a long one, and the on button in its corner, which are the television's.
    let quiet = [QUIET[0], QUIET[1], QUIET[2], 0.3 * alpha];
    o.line(to(ASIDE, half - ROW[1] + 2.0), to(ASIDE, half - ROW[2] - 2.0), 2.0 * ROUND * k, [quiet[0], quiet[1], quiet[2], 0.16 * alpha]);
    o.ring(to(ASIDE, half - ROW[0]), ROUND * k, 1.4, quiet);
    o.ring(to(11.5, half - 6.0), 2.6 * k, 1.4, quiet);
    // Their own names, when it lies still.
    if k > 2.6 && turned > 0.99 {
        let size = 4.4 * k;
        for (i, name) in ["BACK", "PLAY / PAUSE"].into_iter().enumerate() {
            let p = to(-ASIDE, half - ROW[i]);
            let under = at[1] + (if end == End::Left { WIDE * 0.5 } else { -WIDE * 0.5 - 4.0 } + if end == End::Left { 7.5 } else { 0.0 }) * k;
            let across = p[0] + if i == 0 { -4.0 * k * -way } else { 10.0 * k * -way };
            let ink = if i == 0 && lit.back || i == 1 && lit.play { live } else { edge };
            o.text(name, [across, under], Align::Middle, size, ink);
        }
    }
}

/// How wide and tall it is held for play, in the units of `k`.
pub const fn size(k: f32) -> [f32; 2] {
    [LONG * k, WIDE * k]
}

/// Seconds that the picture is there when a menu gives way to play, and the other way about.
pub const TURNS: f64 = 1.5;

/// "Turn the remote", for a moment. `play` when it is to be held sideways now, and how long ago
/// that began.
pub fn turn(o: &mut Overlay, end: End, (play, since): (bool, f64)) {
    if since >= TURNS {
        return;
    }
    let t = (((since - 0.15) / 0.55).clamp(0.0, 1.0)) as f32;
    let t = t * t * (3.0 - 2.0 * t);
    // Keep the runway and sight clear when resuming or changing input in flight.
    let k = 1.5;
    let (wide, tall) = (LONG * k + 180.0, LONG * k + 96.0);
    let (left, top) = (o.width - wide - 40.0, 1_040.0 - tall);
    let middle = left + wide * 0.5;
    o.panel([left, top], [wide, tall], 16.0, [0.012, 0.018, 0.03, 0.78]);
    draw(o, [middle, top + 26.0 + LONG * k * 0.5], k, end, if play { t } else { 1.0 - t }, &Lit::default(), 0.0);
    let words = if play { "HOLD IT LIKE THIS" } else { "HOLD IT UPRIGHT" };
    o.text(words, [middle, top + tall - 24.0], Align::Middle, 24.0, [0.95, 0.97, 1.0, 1.0]);
}

#[test]
fn returning_to_play_keeps_the_remote_clear_of_the_runway() {
    for (width,height) in [(1280,720),(1440,1080),(3840,2160)] {
        for end in [End::Left,End::Right] {
            for since in [0.0,0.425,0.7,TURNS-0.01,TURNS] {
                let mut o = Overlay::new((width,height));
                turn(&mut o,end,(true,since));
                if since == TURNS {
                    assert!(o.is_empty());
                } else {
                    let [l,t,r,b] = o.bounds();
                    assert!(l>width as f32*0.69 && t>height as f32*0.65);
                    assert!(r<width as f32 && b<height as f32);
                }
            }
        }
    }
}
