// Buildings: one box with a pitched roof, drawn once for each. See land/towns.rs. What a wall or a roof is
// made of, and where its windows are, is worked out here from the kind of building and its place.

@group(1) @binding(14) var<uniform> squares: array<vec4f, 1024>;

// So far off that a roof is a flat lid, and only the two walls that face the eye are drawn.
override RICH: bool = false;
override FAR: bool = false;
// True only for the dedicated near-field shopfront pipeline (<= 180 m); all other walls run the lean program.
override SHOP: bool = false;

struct V {
  @builtin(position) clip: vec4f,
  @location(0) p: vec3f,
  @location(1) @interpolate(flat) n: vec3f,
  // Along the wall or across the roof, and up it, metres.
  @location(2) at: vec2f,
  // Length of this wall, height to the eaves, 1 for a roof or -1..-4 for house walls, and a number of its own 0..1.
  @location(3) @interpolate(flat) wall: vec4f,
  @location(4) @interpolate(flat) build: u32,
  @location(5) @interpolate(flat) color: vec3f,
  // Sunlight that reaches it, and w the share the hills let past.
  @location(6) @interpolate(flat) sun: vec4f,
  @location(7) @interpolate(flat) pitch: f32,
  // How far the ground stands over the bottom of a works wall, at its left and its right end.
  @location(8) @interpolate(flat) ground: vec2f,
  // Upper six bits of square: material/shop/prop metadata for commercial blocks and attachments.
  @location(9) @interpolate(flat) extra: u32,
}

const HOUSE = 0u; const BLOCK = 1u; const SHED = 2u; const HANGAR = 3u; const TOWER = 4u; const BARN = 5u; const TANK = 6u;
const TRAILER = 7u; const MAST = 8u; const GLASSHOUSE = 9u; const SILO = 11u; const CONCRETE = 12u; const TIMBER = 13u;
const STEEL = 14u; const CAR = 15u; const CABIN = 16u; const CONTAINER = 17u;
const SHOP_BOARDED = 49u; const AWNING = 50u; const SIGNBOARD = 51u;
const PARAPET_CAP = 52u; const ROOF_UNIT = 53u; const SHOP_PROP = 54u; const CANOPY = 55u;

fn seg_dist(p: vec2f, a: vec2f, b: vec2f) -> f32 {
  let ab = b - a;
  let t = saturate(dot(p - a, ab) / max(dot(ab, ab), 1e-6));
  return length(p - a - ab * t);
}

// Exact stroke font from core/crates/guns-render/src/lettering.rs (4x6 grid, advance 5.6),
// compiled as switch helpers so non-signboard pixels carry zero private-memory footprint.
fn glyph_dist(ch: u32, p: vec2f) -> f32 {
  var d = 10.0;
  switch (ch) {
    case 0u: { d = min(d, seg_dist(p, vec2f(0.,0.), vec2f(0.,4.))); d = min(d, seg_dist(p, vec2f(0.,4.), vec2f(2.,6.))); d = min(d, seg_dist(p, vec2f(2.,6.), vec2f(4.,4.))); d = min(d, seg_dist(p, vec2f(4.,4.), vec2f(4.,0.))); d = min(d, seg_dist(p, vec2f(0.,2.), vec2f(4.,2.))); }
    case 1u: { d = min(d, seg_dist(p, vec2f(0.,0.), vec2f(0.,6.))); d = min(d, seg_dist(p, vec2f(0.,6.), vec2f(3.,6.))); d = min(d, seg_dist(p, vec2f(3.,6.), vec2f(4.,5.))); d = min(d, seg_dist(p, vec2f(4.,5.), vec2f(4.,4.))); d = min(d, seg_dist(p, vec2f(4.,4.), vec2f(3.,3.))); d = min(d, seg_dist(p, vec2f(3.,3.), vec2f(0.,3.))); d = min(d, seg_dist(p, vec2f(3.,3.), vec2f(4.,2.))); d = min(d, seg_dist(p, vec2f(4.,2.), vec2f(4.,1.))); d = min(d, seg_dist(p, vec2f(4.,1.), vec2f(3.,0.))); d = min(d, seg_dist(p, vec2f(3.,0.), vec2f(0.,0.))); }
    case 2u: { d = min(d, seg_dist(p, vec2f(4.,5.), vec2f(3.,6.))); d = min(d, seg_dist(p, vec2f(3.,6.), vec2f(1.,6.))); d = min(d, seg_dist(p, vec2f(1.,6.), vec2f(0.,5.))); d = min(d, seg_dist(p, vec2f(0.,5.), vec2f(0.,1.))); d = min(d, seg_dist(p, vec2f(0.,1.), vec2f(1.,0.))); d = min(d, seg_dist(p, vec2f(1.,0.), vec2f(3.,0.))); d = min(d, seg_dist(p, vec2f(3.,0.), vec2f(4.,1.))); }
    case 3u: { d = min(d, seg_dist(p, vec2f(0.,0.), vec2f(0.,6.))); d = min(d, seg_dist(p, vec2f(0.,6.), vec2f(2.,6.))); d = min(d, seg_dist(p, vec2f(2.,6.), vec2f(4.,4.))); d = min(d, seg_dist(p, vec2f(4.,4.), vec2f(4.,2.))); d = min(d, seg_dist(p, vec2f(4.,2.), vec2f(2.,0.))); d = min(d, seg_dist(p, vec2f(2.,0.), vec2f(0.,0.))); }
    case 4u: { d = min(d, seg_dist(p, vec2f(4.,6.), vec2f(0.,6.))); d = min(d, seg_dist(p, vec2f(0.,6.), vec2f(0.,0.))); d = min(d, seg_dist(p, vec2f(0.,0.), vec2f(4.,0.))); d = min(d, seg_dist(p, vec2f(0.,3.), vec2f(3.,3.))); }
    case 5u: { d = min(d, seg_dist(p, vec2f(4.,6.), vec2f(0.,6.))); d = min(d, seg_dist(p, vec2f(0.,6.), vec2f(0.,0.))); d = min(d, seg_dist(p, vec2f(0.,3.), vec2f(3.,3.))); }
    case 6u: { d = min(d, seg_dist(p, vec2f(4.,5.), vec2f(3.,6.))); d = min(d, seg_dist(p, vec2f(3.,6.), vec2f(1.,6.))); d = min(d, seg_dist(p, vec2f(1.,6.), vec2f(0.,5.))); d = min(d, seg_dist(p, vec2f(0.,5.), vec2f(0.,1.))); d = min(d, seg_dist(p, vec2f(0.,1.), vec2f(1.,0.))); d = min(d, seg_dist(p, vec2f(1.,0.), vec2f(3.,0.))); d = min(d, seg_dist(p, vec2f(3.,0.), vec2f(4.,1.))); d = min(d, seg_dist(p, vec2f(4.,1.), vec2f(4.,3.))); d = min(d, seg_dist(p, vec2f(4.,3.), vec2f(2.,3.))); }
    case 7u: { d = min(d, seg_dist(p, vec2f(0.,0.), vec2f(0.,6.))); d = min(d, seg_dist(p, vec2f(4.,0.), vec2f(4.,6.))); d = min(d, seg_dist(p, vec2f(0.,3.), vec2f(4.,3.))); }
    case 8u: { d = min(d, seg_dist(p, vec2f(1.,0.), vec2f(3.,0.))); d = min(d, seg_dist(p, vec2f(2.,0.), vec2f(2.,6.))); d = min(d, seg_dist(p, vec2f(1.,6.), vec2f(3.,6.))); }
    case 9u: { d = min(d, seg_dist(p, vec2f(0.,1.), vec2f(1.,0.))); d = min(d, seg_dist(p, vec2f(1.,0.), vec2f(3.,0.))); d = min(d, seg_dist(p, vec2f(3.,0.), vec2f(4.,1.))); d = min(d, seg_dist(p, vec2f(4.,1.), vec2f(4.,6.))); }
    case 10u: { d = min(d, seg_dist(p, vec2f(0.,0.), vec2f(0.,6.))); d = min(d, seg_dist(p, vec2f(0.,2.), vec2f(4.,6.))); d = min(d, seg_dist(p, vec2f(1.,3.), vec2f(4.,0.))); }
    case 11u: { d = min(d, seg_dist(p, vec2f(0.,6.), vec2f(0.,0.))); d = min(d, seg_dist(p, vec2f(0.,0.), vec2f(4.,0.))); }
    case 12u: { d = min(d, seg_dist(p, vec2f(0.,0.), vec2f(0.,6.))); d = min(d, seg_dist(p, vec2f(0.,6.), vec2f(2.,3.))); d = min(d, seg_dist(p, vec2f(2.,3.), vec2f(4.,6.))); d = min(d, seg_dist(p, vec2f(4.,6.), vec2f(4.,0.))); }
    case 13u: { d = min(d, seg_dist(p, vec2f(0.,0.), vec2f(0.,6.))); d = min(d, seg_dist(p, vec2f(0.,6.), vec2f(4.,0.))); d = min(d, seg_dist(p, vec2f(4.,0.), vec2f(4.,6.))); }
    case 14u: { d = min(d, seg_dist(p, vec2f(1.,0.), vec2f(0.,1.))); d = min(d, seg_dist(p, vec2f(0.,1.), vec2f(0.,5.))); d = min(d, seg_dist(p, vec2f(0.,5.), vec2f(1.,6.))); d = min(d, seg_dist(p, vec2f(1.,6.), vec2f(3.,6.))); d = min(d, seg_dist(p, vec2f(3.,6.), vec2f(4.,5.))); d = min(d, seg_dist(p, vec2f(4.,5.), vec2f(4.,1.))); d = min(d, seg_dist(p, vec2f(4.,1.), vec2f(3.,0.))); d = min(d, seg_dist(p, vec2f(3.,0.), vec2f(1.,0.))); }
    case 15u: { d = min(d, seg_dist(p, vec2f(0.,0.), vec2f(0.,6.))); d = min(d, seg_dist(p, vec2f(0.,6.), vec2f(3.,6.))); d = min(d, seg_dist(p, vec2f(3.,6.), vec2f(4.,5.))); d = min(d, seg_dist(p, vec2f(4.,5.), vec2f(4.,4.))); d = min(d, seg_dist(p, vec2f(4.,4.), vec2f(3.,3.))); d = min(d, seg_dist(p, vec2f(3.,3.), vec2f(0.,3.))); }
    case 16u: { d = min(d, seg_dist(p, vec2f(1.,0.), vec2f(0.,1.))); d = min(d, seg_dist(p, vec2f(0.,1.), vec2f(0.,5.))); d = min(d, seg_dist(p, vec2f(0.,5.), vec2f(1.,6.))); d = min(d, seg_dist(p, vec2f(1.,6.), vec2f(3.,6.))); d = min(d, seg_dist(p, vec2f(3.,6.), vec2f(4.,5.))); d = min(d, seg_dist(p, vec2f(4.,5.), vec2f(4.,1.))); d = min(d, seg_dist(p, vec2f(4.,1.), vec2f(3.,0.))); d = min(d, seg_dist(p, vec2f(3.,0.), vec2f(1.,0.))); d = min(d, seg_dist(p, vec2f(2.,2.), vec2f(4.,0.))); }
    case 17u: { d = min(d, seg_dist(p, vec2f(0.,0.), vec2f(0.,6.))); d = min(d, seg_dist(p, vec2f(0.,6.), vec2f(3.,6.))); d = min(d, seg_dist(p, vec2f(3.,6.), vec2f(4.,5.))); d = min(d, seg_dist(p, vec2f(4.,5.), vec2f(4.,4.))); d = min(d, seg_dist(p, vec2f(4.,4.), vec2f(3.,3.))); d = min(d, seg_dist(p, vec2f(3.,3.), vec2f(0.,3.))); d = min(d, seg_dist(p, vec2f(2.,3.), vec2f(4.,0.))); }
    case 18u: { d = min(d, seg_dist(p, vec2f(0.,1.), vec2f(1.,0.))); d = min(d, seg_dist(p, vec2f(1.,0.), vec2f(3.,0.))); d = min(d, seg_dist(p, vec2f(3.,0.), vec2f(4.,1.))); d = min(d, seg_dist(p, vec2f(4.,1.), vec2f(4.,2.))); d = min(d, seg_dist(p, vec2f(4.,2.), vec2f(3.,3.))); d = min(d, seg_dist(p, vec2f(3.,3.), vec2f(1.,3.))); d = min(d, seg_dist(p, vec2f(1.,3.), vec2f(0.,4.))); d = min(d, seg_dist(p, vec2f(0.,4.), vec2f(0.,5.))); d = min(d, seg_dist(p, vec2f(0.,5.), vec2f(1.,6.))); d = min(d, seg_dist(p, vec2f(1.,6.), vec2f(3.,6.))); d = min(d, seg_dist(p, vec2f(3.,6.), vec2f(4.,5.))); }
    case 19u: { d = min(d, seg_dist(p, vec2f(0.,6.), vec2f(4.,6.))); d = min(d, seg_dist(p, vec2f(2.,6.), vec2f(2.,0.))); }
    case 20u: { d = min(d, seg_dist(p, vec2f(0.,6.), vec2f(0.,1.))); d = min(d, seg_dist(p, vec2f(0.,1.), vec2f(1.,0.))); d = min(d, seg_dist(p, vec2f(1.,0.), vec2f(3.,0.))); d = min(d, seg_dist(p, vec2f(3.,0.), vec2f(4.,1.))); d = min(d, seg_dist(p, vec2f(4.,1.), vec2f(4.,6.))); }
    case 21u: { d = min(d, seg_dist(p, vec2f(0.,6.), vec2f(2.,0.))); d = min(d, seg_dist(p, vec2f(2.,0.), vec2f(4.,6.))); }
    case 22u: { d = min(d, seg_dist(p, vec2f(0.,6.), vec2f(1.,0.))); d = min(d, seg_dist(p, vec2f(1.,0.), vec2f(2.,3.))); d = min(d, seg_dist(p, vec2f(2.,3.), vec2f(3.,0.))); d = min(d, seg_dist(p, vec2f(3.,0.), vec2f(4.,6.))); }
    case 23u: { d = min(d, seg_dist(p, vec2f(0.,0.), vec2f(4.,6.))); d = min(d, seg_dist(p, vec2f(0.,6.), vec2f(4.,0.))); }
    case 24u: { d = min(d, seg_dist(p, vec2f(0.,6.), vec2f(2.,3.))); d = min(d, seg_dist(p, vec2f(2.,3.), vec2f(4.,6.))); d = min(d, seg_dist(p, vec2f(2.,3.), vec2f(2.,0.))); }
    case 25u: { d = min(d, seg_dist(p, vec2f(0.,6.), vec2f(4.,6.))); d = min(d, seg_dist(p, vec2f(4.,6.), vec2f(0.,0.))); d = min(d, seg_dist(p, vec2f(0.,0.), vec2f(4.,0.))); }
    case 26u: { d = min(d, seg_dist(p, vec2f(4.,0.), vec2f(0.,4.))); d = min(d, seg_dist(p, vec2f(0.,4.), vec2f(0.,5.))); d = min(d, seg_dist(p, vec2f(0.,5.), vec2f(1.,6.))); d = min(d, seg_dist(p, vec2f(1.,6.), vec2f(2.,5.))); d = min(d, seg_dist(p, vec2f(2.,5.), vec2f(2.,4.))); d = min(d, seg_dist(p, vec2f(2.,4.), vec2f(0.,2.))); d = min(d, seg_dist(p, vec2f(0.,2.), vec2f(0.,1.))); d = min(d, seg_dist(p, vec2f(0.,1.), vec2f(1.,0.))); d = min(d, seg_dist(p, vec2f(1.,0.), vec2f(2.,0.))); d = min(d, seg_dist(p, vec2f(2.,0.), vec2f(4.,2.))); }
    default: {}
  }
  return d;
}

fn shop_name_len(id: u32) -> u32 {
  switch (id) {
    case 0u: { return 16u; }
    case 1u: { return 12u; }
    case 2u: { return 13u; }
    case 3u: { return 7u; }
    case 4u: { return 5u; }
    case 5u: { return 5u; }
    case 6u: { return 4u; }
    case 7u: { return 5u; }
    case 8u: { return 6u; }
    case 9u: { return 10u; }
    case 10u: { return 6u; }
    case 11u: { return 10u; }
    case 12u: { return 8u; }
    case 13u: { return 4u; }
    case 14u: { return 10u; }
    case 15u: { return 9u; }
    case 16u: { return 4u; }
    case 17u: { return 3u; }
    case 18u: { return 11u; }
    case 19u: { return 14u; }
    case 20u: { return 10u; }
    case 21u: { return 9u; }
    case 22u: { return 14u; }
    case 23u: { return 13u; }
    case 24u: { return 13u; }
    case 25u: { return 12u; }
    default: { return 3u; }
  }
}

fn shop_name_word(id: u32, w: u32) -> u32 {
  switch (id * 4u + w) {
    case 0u: { return 0x0d040f12u; }
    case 1u: { return 0x1b031100u; }
    case 2u: { return 0x03110007u; }
    case 3u: { return 0x04110016u; }
    case 4u: { return 0x000d040au; }
    case 5u: { return 0x0e021b08u; }
    case 6u: { return 0x04040505u; }
    case 8u: { return 0x0a020013u; }
    case 9u: { return 0x1a1b040bu; }
    case 10u: { return 0x0800011bu; }
    case 11u: { return 0x1b1b1b13u; }
    case 12u: { return 0x0d14000bu; }
    case 13u: { return 0x1b181103u; }
    case 16u: { return 0x1919080fu; }
    case 17u: { return 0x1b1b1b00u; }
    case 20u: { return 0x04111813u; }
    case 21u: { return 0x1b1b1b12u; }
    case 24u: { return 0x0d16000fu; }
    case 28u: { return 0x0a0e0e01u; }
    case 29u: { return 0x1b1b1b12u; }
    case 32u: { return 0x040a0001u; }
    case 33u: { return 0x1b1b1811u; }
    case 36u: { return 0x0513140eu; }
    case 37u: { return 0x04131308u; }
    case 38u: { return 0x1b1b1211u; }
    case 40u: { return 0x01110001u; }
    case 41u: { return 0x1b1b1104u; }
    case 44u: { return 0x0e131400u; }
    case 45u: { return 0x11000f1bu; }
    case 46u: { return 0x1b1b1213u; }
    case 48u: { return 0x1100070fu; }
    case 49u: { return 0x1802000cu; }
    case 52u: { return 0x080b0403u; }
    case 56u: { return 0x11000406u; }
    case 57u: { return 0x121b1a1bu; }
    case 58u: { return 0x1b1b080au; }
    case 60u: { return 0x1b181103u; }
    case 61u: { return 0x030e0e06u; }
    case 62u: { return 0x1b1b1b12u; }
    case 64u: { return 0x0d040f0eu; }
    case 68u: { return 0x1b040208u; }
    case 72u: { return 0x040b0d08u; }
    case 73u: { return 0x0e071b13u; }
    case 74u: { return 0x1b0b0413u; }
    case 76u: { return 0x13110e0du; }
    case 77u: { return 0x0d110407u; }
    case 78u: { return 0x04110f1bu; }
    case 79u: { return 0x1b1b1212u; }
    case 80u: { return 0x1b180001u; }
    case 81u: { return 0x0f0f1412u; }
    case 82u: { return 0x1b1b180bu; }
    case 84u: { return 0x0a080d0au; }
    case 85u: { return 0x0b00071bu; }
    case 86u: { return 0x1b1b1b0bu; }
    case 88u: { return 0x02000b06u; }
    case 89u: { return 0x1b110408u; }
    case 90u: { return 0x0d080b02u; }
    case 91u: { return 0x1b1b0208u; }
    case 92u: { return 0x14110f12u; }
    case 93u: { return 0x0c1b0402u; }
    case 94u: { return 0x040a1100u; }
    case 95u: { return 0x1b1b1b13u; }
    case 96u: { return 0x01110007u; }
    case 97u: { return 0x1b11140eu; }
    case 98u: { return 0x12141113u; }
    case 99u: { return 0x1b1b1b13u; }
    case 100u: { return 0x010c0813u; }
    case 101u: { return 0x071b1104u; }
    case 102u: { return 0x0412140eu; }
    default: { return 0x1b1b1b1bu; }
  }
}

// Render one of the 26 invented shop/building/status words in lettering.rs's 4x6 stroke font, centred left-to-right on `board_size`.
fn shop_word(word_id: u32, at: vec2f, board_size: vec2f, wide: f32) -> f32 {
  let id = min(word_id, 25u);
  let n_chars = shop_name_len(id);
  let total_g = f32(n_chars) * 5.6 - 1.6;
  // Fit cleanly inside the board with generous margins; flip x because wall uv.x runs right-to-left from outside.
  let max_h = board_size.y * 0.60;
  let max_w = board_size.x * 0.86;
  let scale = min(max_h / 6.0, max_w / max(total_g, 1.0));
  if (scale <= 0.002) { return 0.0; }
  let at_ltr = vec2f(board_size.x - at.x, at.y);
  let g = (at_ltr - board_size * 0.5) / scale + vec2f(total_g * 0.5, 3.0);
  if (g.x < -0.7 || g.x > total_g + 0.7 || g.y < -0.7 || g.y > 6.7) { return 0.0; }
  let px_g = wide / scale;
  let sharp = 1.0 - smoothstep(0.75, 1.95, px_g);
  if (sharp <= 0.001) {
    let strip = band(g.y, 3.0, 2.2, px_g) * band(g.x, total_g * 0.5, total_g * 0.5, px_g);
    return strip * 0.38;
  }
  let idx = clamp(i32(floor((g.x + 0.8) / 5.6)), 0, i32(n_chars) - 1);
  let word_pack = shop_name_word(id, u32(idx) / 4u);
  let ch = (word_pack >> ((u32(idx) & 3u) * 8u)) & 255u;
  let local = vec2f(g.x - f32(idx) * 5.6, g.y);
  let d = glyph_dist(ch, local);
  let r = 0.62;
  let aa = max(px_g * 0.65, 0.08);
  let ink = 1.0 - smoothstep(r - aa, r + aa, d);
  let strip = band(g.y, 3.0, 2.2, max(px_g, 0.2)) * band(g.x, total_g * 0.5, total_g * 0.5, max(px_g, 0.2));
  return mix(strip * 0.38, ink, sharp);
}

// Shop accent colour per shop_id (0..15): varied muted Alaskan storefront palettes (switch avoids private-memory arrays).
fn shop_accent(shop_id: u32) -> vec3f {
  switch (shop_id & 15u) {
    case 0u: { return vec3f(0.28, 0.065, 0.042); }  // SPENARD HARDWARE
    case 1u: { return vec3f(0.11, 0.068, 0.042); }  // KENAI COFFEE
    case 2u: { return vec3f(0.032, 0.145, 0.135); } // TACKLE & BAIT
    case 3u: { return vec3f(0.055, 0.135, 0.245); } // LAUNDRY
    case 4u: { return vec3f(0.36, 0.070, 0.040); }  // PIZZA
    case 5u: { return vec3f(0.055, 0.065, 0.078); } // TYRES
    case 6u: { return vec3f(0.38, 0.245, 0.045); }  // PAWN
    case 7u: { return vec3f(0.055, 0.145, 0.085); } // BOOKS
    case 8u: { return vec3f(0.32, 0.145, 0.072); }  // BAKERY
    case 9u: { return vec3f(0.075, 0.125, 0.072); } // OUTFITTERS
    case 10u: { return vec3f(0.045, 0.085, 0.185); } // BARBER
    case 11u: { return vec3f(0.30, 0.055, 0.055); } // AUTO PARTS
    case 12u: { return vec3f(0.045, 0.175, 0.145); } // PHARMACY
    case 13u: { return vec3f(0.18, 0.095, 0.045); } // DELI
    case 14u: { return vec3f(0.048, 0.115, 0.195); } // GEAR & SKI
    default: { return vec3f(0.24, 0.165, 0.085); }  // DRY GOODS
  }
}

fn car_sort(b: f32) -> u32 { return min(u32(fract(b * 7.0) * 3.0), 2u); }
// Seven sorts of tower: pale concrete, buff stone, brown brick, white panels, and three kinds of glass.
fn tower_sort(a: f32) -> u32 { return min(u32(a * 7.0), 6u); }
fn tower_wall(a: f32) -> vec3f {
  switch (tower_sort(a)) {
    case 0u: { return vec3f(0.42, 0.40, 0.36); }
    case 1u: { return vec3f(0.36, 0.28, 0.19); }
    case 2u: { return vec3f(0.175, 0.105, 0.084); }
    case 3u: { return vec3f(0.58, 0.57, 0.54); }
    case 4u: { return vec3f(0.085, 0.105, 0.125); }
    case 5u: { return vec3f(0.10, 0.080, 0.055); }
    default: { return vec3f(0.26, 0.28, 0.29); }
  }
}
// How much of its walls is glass, all told.
fn tower_glass(a: f32) -> f32 {
  switch (tower_sort(a)) {
    case 0u: { return 0.38; }
    case 1u: { return 0.32; }
    case 2u: { return 0.28; }
    case 3u: { return 0.45; }
    case 4u: { return 0.92; }
    case 5u: { return 0.85; }
    default: { return 0.70; }
  }
}
fn tower_room_width(style: u32) -> f32 {
  switch (style) {
    case 1u: { return 2.3; }
    case 2u: { return 4.6; }
    case 3u: { return 3.3; }
    case 6u: { return 4.5; }
    default: { return 3.0; }
  }
}
fn works_trim(seed: i32) -> vec3f {
  switch (u32(seed) % 5u) {
    case 0u: { return vec3f(0.045, 0.120, 0.130); }
    case 1u: { return vec3f(0.240, 0.055, 0.030); }
    case 2u: { return vec3f(0.050, 0.085, 0.165); }
    case 3u: { return vec3f(0.270, 0.170, 0.060); }
    default: { return vec3f(0.060, 0.125, 0.070); }
  }
}
fn eaves_bulb(idx: u32) -> vec3f {
  switch (idx % 5u) {
    case 0u: { return vec3f(1.45, 0.92, 0.28); }
    case 1u: { return vec3f(1.35, 0.16, 0.12); }
    case 2u: { return vec3f(0.18, 1.10, 0.28); }
    case 3u: { return vec3f(0.24, 0.58, 1.45); }
    default: { return vec3f(1.40, 0.52, 0.12); }
  }
}

fn wall_color(build: u32, a: f32, b: f32) -> vec3f {
  switch (build) {
    case HOUSE: {
      // Siding: greys, tans, browns, a few blues, greens and barn reds.
      var c = mix(vec3f(0.36, 0.34, 0.30), vec3f(0.215, 0.195, 0.165), b);
      if (a < 0.16) { c = mix(vec3f(0.135, 0.175, 0.215), vec3f(0.235, 0.275, 0.300), b); }
      else if (a < 0.28) { c = mix(vec3f(0.120, 0.150, 0.110), vec3f(0.210, 0.225, 0.170), b); }
      else if (a < 0.36) { c = mix(vec3f(0.215, 0.060, 0.045), vec3f(0.260, 0.130, 0.080), b); }
      else if (a < 0.52) { c = mix(vec3f(0.150, 0.095, 0.055), vec3f(0.235, 0.160, 0.095), b); }
      else if (a < 0.66) { c = vec3f(0.56, 0.55, 0.51); }
      return c;
    }
    case SHED: { return mix(vec3f(0.42, 0.42, 0.40), select(vec3f(0.17, 0.22, 0.27), vec3f(0.36, 0.31, 0.23), a > 0.5), b * 0.8); }
    case HANGAR: { return mix(vec3f(0.50, 0.475, 0.415), vec3f(0.36, 0.365, 0.355), b); }
    case TOWER: { return tower_wall(a) * (0.85 + 0.3 * b); }
    case BARN: { return select(vec3f(0.250, 0.052, 0.036), vec3f(0.38, 0.37, 0.34), a > 0.6); }
    case TANK: { return mix(vec3f(0.56, 0.56, 0.53), vec3f(0.44, 0.42, 0.36), a); }
    case SILO: { return vec3f(0.44, 0.45, 0.45); }
    case TRAILER: { return mix(vec3f(0.52, 0.51, 0.47), vec3f(0.30, 0.31, 0.30), a); }
    case MAST: { return select(vec3f(0.60, 0.58, 0.55), vec3f(0.50, 0.075, 0.035), fract(b * 7.0) > 0.5); }
    case GLASSHOUSE: { return vec3f(0.40, 0.44, 0.43); }
    case 20u: { return vec3f(0.53,0.072,0.026); }
    case 21u: { return vec3f(0.74,0.76,0.79); }
    case 22u: { return vec3f(0.32,0.33,0.35); }
    case 23u: { return vec3f(0.38,0.086,0.043); }
    case 24u, CONCRETE: { return vec3f(0.285, 0.278, 0.258); }
    case TIMBER: { return vec3f(0.120, 0.098, 0.078); }
    case STEEL: { return vec3f(0.30, 0.31, 0.31); }
    case CAR: {   // the same as `paint` of parked.rs
      if (a < 0.16) { return vec3f(0.055, 0.10, 0.20); }
      if (a < 0.24) { return vec3f(0.24, 0.045, 0.035); }
      if (a < 0.46) { return mix(vec3f(0.045, 0.05, 0.055), vec3f(0.13, 0.135, 0.14), b); }
      if (a < 0.54) { return vec3f(0.050, 0.115, 0.085); }
      if (a < 0.60) { return vec3f(0.30, 0.215, 0.12); }
      if (a < 0.78) { return mix(vec3f(0.21, 0.225, 0.24), vec3f(0.36, 0.37, 0.38), b); }
      return mix(vec3f(0.50, 0.50, 0.50), vec3f(0.66, 0.66, 0.64), b);
    }
    case CABIN: { return vec3f(0.018, 0.022, 0.026); }
    case CONTAINER: {
      var paint = vec3f(0.27, 0.27, 0.27);
      switch (min(u32(a * 6.0), 5u)) {
        case 0u: { paint = vec3f(0.050, 0.095, 0.200); }
        case 1u: { paint = vec3f(0.235, 0.050, 0.030); }
        case 2u: { paint = vec3f(0.50, 0.50, 0.48); }
        case 3u: { paint = vec3f(0.255, 0.090, 0.030); }
        case 4u: { paint = vec3f(0.060, 0.130, 0.085); }
        default: {}
      }
      return paint * (0.75 + 0.4 * b);
    }
    default: { return mix(vec3f(0.335, 0.300, 0.250), vec3f(0.270, 0.275, 0.280), a) * (0.72 + 0.5 * b); }
  }
}

fn roof_color(build: u32, a: f32, b: f32) -> vec3f {
  switch (build) {
    case HOUSE: { return mix(mix(vec3f(0.052, 0.054, 0.056), vec3f(0.095, 0.076, 0.058), b), vec3f(0.048, 0.082, 0.062), step(0.82, a)); }
    case SHED, HANGAR: { return mix(vec3f(0.40, 0.41, 0.41), vec3f(0.255, 0.265, 0.270), b); }
    case BARN: { return mix(vec3f(0.36, 0.36, 0.35), vec3f(0.215, 0.145, 0.105), a); }
    case TRAILER: { return vec3f(0.40, 0.40, 0.385); }
    case BLOCK, TOWER: { return mix(vec3f(0.215, 0.212, 0.205), vec3f(0.460, 0.455, 0.440), b * b); }
    case CABIN: { return wall_color(CAR, b, a); }
    default: { return wall_color(build, b, a); }
  }
}

// A long low block is several fronts side by side, as a street has them; one with more floors is one building.
fn fronts(long: f32, tall: f32) -> f32 { return select(1., clamp(floor(long / 19. + 0.5), 1., 12.), tall < 15.); }

// Lightweight per-front hash: which window style and two random seeds (zero array allocation).
struct Front { windows: u32, own: vec2f }

fn front_of(in: V) -> Front {
  let code = -in.wall.z;
  let count = floor(code / 8.);
  let side = code - 8. * count;
  let long = in.wall.x;
  let along = select(long - in.at.x, in.at.x, side < 1.5);
  var k = select(0., clamp(floor(along / long * count), 0., count - 1.), side < 2.5);
  if (side > 2.5 && side < 3.5) { k = count - 1.; }
  let h = mixed(vec2i(i32(k), i32(in.wall.w * 9000.)), 741u);
  return Front(min(u32(chance(h >> 13u) * 3.), 2u), vec2f(chance(h), chance(h >> 7u)));
}

@vertex fn vs(@builtin(vertex_index) i: u32, @location(0) at: vec4f, @location(1) size: vec2u, @location(2) kind: vec2u, @location(3) square: u32) -> V {
  let split_house = kind.y >= 64u && kind.y < 192u;
  let is_garage = kind.y >= 128u && kind.y < 192u;
  let fine_h = kind.y >= AWNING && kind.y <= CANOPY;
  let pacific_special = kind.y >= 38u && kind.y <= 46u;
  let extra = square >> 10u;
  var build = kind.y;
  if (pacific_special) { build = CONCRETE; }
  if (split_house || (kind.y == 25u || kind.y == 30u) || kind.y == 26u) { build = HOUSE; }
  if (kind.y == 29u) { build = BLOCK; }
  if (kind.y >= 33u && kind.y <= 35u) { build = CONCRETE; }
  if (kind.y == 31u || kind.y == 32u) { build = CONCRETE; }
  if (kind.y == 27u || kind.y == 28u) { build = TOWER; }
  let h = mixed(vec2i(i32(round(at.x * 32767.0)), i32(round(at.z * 32767.0))), 700u);
  var a = chance(h);
  if (kind.y == 27u) { a = 0.96; }
  var b = chance(mixed(vec2i(i32(h & 0xffffu), 3), 701u));
  if (split_house) {
    let ph = mixed(vec2i(i32(kind.y & 31u), 19), 703u);
    a = chance(ph);
    b = chance(mixed(vec2i(i32(ph & 0xffffu), 3), 701u));
  }
  let turn = at.w * 3.14159265;
  let s = sin(turn); let c = cos(turn);
  let place = at.xyz * 32767.0 / 16.0 + squares[square & 1023u].xyz;
  // Close by a parked car is a model: see parked.rs.
  if ((build == CAR || build == CABIN) && (kind.x == 0u || (!FAR && dot(place.xz, place.xz) < land.paint.w))) {
    var none: V;
    none.clip = vec4f(2.0, 2.0, 2.0, 1.0);
    return none;
  }
  // Smooth pop-free fade for close-only commercial attachments before CPU culling drops them.
  var attach_keep = 1.0;
  if (fine_h) {
    if (FAR) {
      var none: V;
      none.clip = vec4f(2.0, 2.0, 2.0, 1.0);
      return none;
    }
    var sz = 0.52;
    switch (build) {
      case CANOPY: { sz = 0.78; }
      case PARAPET_CAP: { sz = 0.72; }
      case AWNING: { sz = 0.62; }
      case ROOF_UNIT: { sz = 0.58; }
      case SIGNBOARD: { sz = 0.52; }
      default: { sz = 0.34; }
    }
    let least = select(0.0022, 0.0016, RICH);
    let cutoff = sz / least;
    attach_keep = 1.0 - smoothstep(cutoff * 0.70, cutoff * 0.96, length(place));
    if (attach_keep <= 0.001) {
      var none: V;
      none.clip = vec4f(2.0, 2.0, 2.0, 1.0);
      return none;
    }
  }
  let half = vec2f(size) / 32.0;       // along x: the long side; y: the short one
  var tall = f32(kind.x) * select(0.5, 0.0625, fine_h);
  if (is_garage) { tall -= 0.35 * fract(a * 5.0); }
  if (build == STEEL && kind.x != 5u) { tall = 0.07; }
  // How far the ridge stands above the eaves.
  var rise = 0.0;
  switch (build) {
    case HOUSE: {
      rise = min(half.y * (0.55 + 0.35 * b), tall * 0.45);
      if (is_garage) {
        rise = min(min(half.y * (0.45 + 0.25 * b), tall * 0.42), max(tall - 2.48, 0.35));
      }
    }
    case BARN: { rise = min(half.y * 0.75, tall * 0.5); }
    case HANGAR, GLASSHOUSE: { rise = min(half.y * 0.30, tall * 0.45); }
    case SHED: { rise = half.y * 0.09; }
    case TRAILER: { rise = 0.35; }
    default: {}
  }
  if ((kind.y == 25u || kind.y == 30u)) { rise = 0.0; }
  let eaves = tall - rise;
  let over = select(0.0, 0.45, build == HOUSE || build == BARN);
  var q = vec3f(0.0);   // along, up, across
  var n = vec3f(0.0);
  var uv = vec2f(0.0);
  var wall = vec4f(0.0, eaves, 0.0, a);
  if (FAR) {
    // Two triangles a face, and which of the two faces on each side is told by where the eye is.
    var corners = array(vec2f(-1.0, 0.0), vec2f(-1.0, 1.0), vec2f(1.0, 1.0), vec2f(-1.0, 0.0), vec2f(1.0, 1.0), vec2f(1.0, 0.0));
    let k = corners[i % 6u];
    let level = tall - rise * 0.5;
    if (i < 6u) {
      let hand = select(1.0, -1.0, place.x * -c + place.z * s > 0.0);
      q = vec3f(k.x * half.x * hand, k.y * level, half.y * hand);
      n = vec3f(0.0, 0.0, hand);
      uv = vec2f((k.x + 1.0) * half.x, k.y * level);
      wall.x = 2.0 * half.x;
    } else if (i < 12u) {
      let hand = select(1.0, -1.0, place.x * s + place.z * c > 0.0);
      q = vec3f(half.x * hand, k.y * level, -k.x * half.y * hand);
      n = vec3f(hand, 0.0, 0.0);
      uv = vec2f((k.x + 1.0) * half.y, k.y * level);
      wall.x = 2.0 * half.y;
    } else {
      q = vec3f(k.x * half.x, level, (1.0 - 2.0 * k.y) * half.y);
      // One slope or the other, so that a roof still shines or not as it should.
      let lean = select(-1.0, 1.0, a > 0.5) * rise;
      n = normalize(vec3f(0.0, half.y, lean));
      uv = vec2f((k.x + 1.0) * half.x, k.y * half.y);
      wall = vec4f(2.0 * half.x, half.y, 1.0, a);
    }
  } else if (i < 8u) {
    // The long walls, each from bottom left, up, over and down as seen from outside.
    let hand = select(1.0, -1.0, i >= 4u);
    let k = i & 3u;
    let x = select(-1.0, 1.0, k >= 2u) * half.x;
    let y = select(0.0, eaves, k == 1u || k == 2u);
    q = vec3f(x * hand, y, half.y * hand);
    n = vec3f(0.0, 0.0, hand);
    uv = vec2f(x + half.x, y);
    wall.x = 2.0 * half.x;
  } else if (i < 18u) {
    // The ends: up to the eaves, to the ridge, and down again.
    let j = i - 8u;
    let hand = select(1.0, -1.0, j >= 5u);
    let k = j % 5u;
    let x = select(select(1.0, 0.0, k == 2u), -1.0, k < 2u) * half.y;
    let y = select(select(eaves, tall, k == 2u), 0.0, k == 0u || k == 4u);
    q = vec3f(half.x * hand, y, -x * hand);
    n = vec3f(hand, 0.0, 0.0);
    uv = vec2f(x + half.y, y);
    wall.x = 2.0 * half.y;
  } else {
    let j = i - 18u;
    let hand = select(1.0, -1.0, j >= 4u);
    let k = j & 3u;
    let sx = select(-1.0, 1.0, k >= 2u);
    let local_x = sx * hand;
    var end_over = over;
    if (kind.y >= 128u && kind.y < 160u && local_x < 0.0) { end_over = 0.0; }
    if (kind.y >= 160u && kind.y < 192u && local_x > 0.0) { end_over = 0.0; }
    let x = sx * (half.x + end_over);
    let top = k == 1u || k == 2u;
    let slip = select(rise * over / max(half.y, 0.1), 0.0, top);
    q = vec3f(x * hand, select(eaves - slip, tall, top), select(half.y + over, 0.0, top) * hand);
    n = normalize(vec3f(0.0, half.y, rise * hand));
    uv = vec2f(x + half.x, select(half.y, 0.0, top));
    if (build == HOUSE && !top) { uv.y += over; }
    wall = vec4f(2.0 * half.x, half.y, 1.0, a);
  }
  // Use the whole roof footprint for both the two slopes and the distant lid.
  if (wall.z == 1.0 && (build == BLOCK || build == SHOP_BOARDED || build == TOWER || fine_h)) {
    uv = q.xz + half;
    wall.y = 2.0 * half.y;
  }
  if (build == AWNING) {
    // Sloped shopfront awning (styles 0, 1, 3) or flat architectural steel canopy (style 2).
    let sloped = (extra >> 4u) != 2u;
    if (sloped && q.y > 0.01) {
      let t_out = saturate((q.z + half.y) / max(2.0 * half.y, 0.05));
      q.y = mix(tall, tall * 0.28, t_out);
      if (wall.z > 0.5) {
        n = normalize(vec3f(0.0, 2.0 * half.y, tall * 0.72));
      }
    }
    if (attach_keep < 0.999) {
      q.z = mix(-half.y, q.z, attach_keep);
      q.y *= mix(0.2, 1.0, attach_keep);
    }
  } else if (build == SIGNBOARD || build == CANOPY) {
    if (attach_keep < 0.999) {
      q.z = mix(-half.y, q.z, attach_keep);
      q.y *= mix(0.25, 1.0, attach_keep);
    }
  } else if (fine_h && attach_keep < 0.999) {
    let shrink = mix(0.25, 1.0, attach_keep);
    q = vec3f(q.x * shrink, q.y * attach_keep, q.z * shrink);
  }
  if (build == CABIN) {
    // A car, a tall one, or a truck with a bed behind.
    // How much of the box, how far forward of the middle, and how tall.
    var shape = vec3f(0.80, -0.15, 0.92);
    switch (car_sort(b)) { case 1u: { shape = vec3f(1.0, -0.45, 1.3); } case 2u: { shape = vec3f(0.56, 0.30, 1.2); } default: {} }
    let drawn_in = vec2f(select(select(0.80, 0.95, car_sort(b) == 1u && q.x < 0.0), 1.0, q.y == 0.0), select(0.86, 1.0, q.y == 0.0));
    // The bonnet falls away before the windscreen, so its foot reaches down to it.
    q = vec3f(q.x * shape.x * drawn_in.x + shape.y, select(q.y * shape.z, -0.2, q.y == 0.0), q.z * drawn_in.y);
  }
  if (build == CAR && q.y > 0.0) {
    // The sides lean in, the bonnet slopes, and both ends round off at the top.
    q = vec3f(q.x * select(0.95, 0.93, q.x > 0.0), q.y * select(0.97, 0.80, q.x > 0.0), q.z * 0.92);
  }
  if (build == MAST) {
    // Drawn in to a point, so that it reads as a lattice from afar.
    let thin = 1.0 - 0.8 * q.y / tall;
    q = vec3f(q.x * thin, q.y, q.z * thin);
  }
  // Sunk a little, so that no gap shows on uneven ground.
  // Alaska commercial blocks and towers stand at street-side floor height (uv.y = 0) and drop a plain concrete foot down to grade.
  let commercial = !PACIFIC && (build == BLOCK || build == SHOP_BOARDED || build == TOWER);
  if (PACIFIC && build == TOWER && square >> 10u != 0u && q.y == 0.) { q.y = -0.125*f32(square >> 10u); }
  if (kind.y == 29u && q.y == 0.) { q.y = -0.5; }
  if (commercial && wall.z == 0.0 && q.y == 0.0) {
    var drop = 3.0;
    if (!FAR) {
      let corner = place + vec3f(q.x * s - q.z * c, 0.0, q.x * c + q.z * s);
      let wp = place_of(corner);
      if (max(abs(wp.x), abs(wp.y)) < NEAR_HALF - 60.0) {
        let g = ground_height(wp);
        drop = clamp((place.y + frame.eye.y) - g + 0.85, 0.8, 12.0);
      }
    }
    q.y = -drop;
    uv.y = -drop;
  } else if (!commercial && q.y == 0.0 && build != CONCRETE && (build < STEEL || build == SHOP_BOARDED) && kind.y != 25u && kind.y != 30u) {
    q.y = -0.8;
  }
  // Along is the heading; across is to its left, which keeps every face the right way round.
  if (build == STEEL) {
    for (var k = 0u; k < 64u; k++) {
      let panel = land.panels[k];
      if (dot(panel.zw,panel.zw)<0.5) { break; }
      // Packed centres are rounded to a sixteenth of a metre.
      let delta = place.xz-panel.xy;
      if (dot(delta,delta)<0.0144) {
        let up = select(select(0.,1.1,kind.x==2u),2.2,kind.x==1u);
        let h = q.y+up;
        let tilt = panel.z;
        let upright = panel.w;
        q = vec3f(q.x,h*upright+q.z*tilt-up+0.06*abs(tilt),q.z*upright-h*tilt);
        n = vec3f(n.x,n.y*upright+n.z*tilt,n.z*upright-n.y*tilt);
        break;
      }
    }
  }
  // Only the wall bottoms descend. Keep siding, windows and the ridge level.
  if (build == HOUSE && wall.z == 0. && q.y == 0.) {
    q.y = -0.125*f32(square >> 10u);
    uv.y = q.y;
  }
  if (kind.y == 28u) {
    let taper = 1.0 - 0.96 * q.y / tall;
    q = vec3f(q.x*taper,q.y,q.z*taper);
    n = normalize(n + vec3f(0.0,0.96*dot(abs(n.xz),half)/tall,0.0));
  }
  // Beams of the long bridges, and the slabs and rails of the others, which slope no more than a road.
  let slab = kind.y == CONCRETE && (square >> 10u) != 0u;
  if ((build >= 20u && build <= 24u) || slab) {
    let pitch = (f32(square >> 10u)-32.0)*select(0.04,0.005,slab);
    let h = q.y-tall*0.5;
    let u = cos(pitch);
    let v = sin(pitch);
    q = vec3f(q.x*u-h*v, q.x*v+h*u+tall*0.5, q.z);
    n = vec3f(n.x*u-n.y*v, n.x*v+n.y*u, n.z);
  }
  var p = place + vec3f(q.x * s - q.z * c, q.y, q.x * c + q.z * s);
  // Decide in local space before rotating. A diagonal house used to
  // qualify two walls as the front, including a narrow gable.
  if (build == HOUSE && wall.z == 0.) {
    wall.z = select(select(-4.,-3.,n.x>0.),select(-2.,-1.,n.z>0.),abs(n.z)>0.5);
    if (split_house && !is_garage && wall.z == -1.) { wall.z = -8.; }
    if (is_garage && wall.z == -1.) { wall.z = -6.; }
    let join_pos = (kind.y >= 64u && kind.y < 96u) || (kind.y >= 160u && kind.y < 192u);
    let join_neg = (kind.y >= 96u && kind.y < 128u) || (kind.y >= 128u && kind.y < 160u);
    if ((join_pos && wall.z == -3.) || (join_neg && wall.z == -4.)) { wall.z = -7.; }
  }
  if (kind.y == 30u && wall.z == -1.) { wall.z = -5.; }
  if (!PACIFIC && (kind.y == BLOCK || kind.y == SHOP_BOARDED) && wall.z == 0.) {
    let side = select(select(4., 3., n.x > 0.), select(2., 1., n.z > 0.), abs(n.z) > 0.5);
    // Split shop units already carry one shop per Box; unsplit wide blocks use side + 8 * count.
    wall.z = -(side + 8. * select(fronts(2. * half.x, tall), 1., tall <= 15.5));
  }
  if (!PACIFIC && fine_h && wall.z == 0.) {
    wall.z = -select(select(4., 3., n.x > 0.), select(2., 1., n.z > 0.), abs(n.z) > 0.5);
  }
  let facing = vec3f(n.x * s - n.z * c, n.y, n.x * c + n.z * s);
  let height = p.y + frame.eye.y;
  p.y -= fallen(p.xz);
  let lit = past_hills(outlook(place_of(p)), height + 2.0);
  let roof = wall.z > 0.5;
  var color = select(wall_color(build, a, b), roof_color(build, b, a), roof);
  if (!roof && ((kind.y == 25u || kind.y == 30u) || kind.y == 26u)) {
    var paints = array(vec3f(0.78,0.67,0.53),vec3f(0.50,0.69,0.74),vec3f(0.84,0.55,0.45),vec3f(0.88,0.86,0.78));
    color = paints[min(3u,u32(4.0*a))];
    if (kind.y == 26u && b > 0.42) { color = vec3f(0.90,0.88,0.81); }
  }
  if (build == CABIN) { color = wall_color(CAR, a, b); }
  if (kind.y >= 33u && kind.y <= 35u) { wall.w = f32(kind.y); }
  if (kind.y == 31u || kind.y == 32u) {
    color = mix(vec3f(0.65,0.12,0.07),vec3f(0.06,0.39,0.45),step(0.5,a));
    if (kind.y == 32u) { wall.w = 36.0 + a; }
  }
  if (kind.y == 29u) { color = vec3f(0.86,0.89,0.87); }
  if (PACIFIC && (build == BLOCK || build == TOWER || build == HOUSE)) {
    let spot = place_of(p);
    if (roof && spot.y > 30000.) { color = vec3f(0.86,0.89,0.92); }
    if (!roof && kind.y != 27u && kind.y != 28u) {
      if (build == BLOCK && kind.y != 29u) {
        if (spot.y > 14000. && spot.y < 20000.) { color = mix(vec3f(0.23,0.48,0.52),vec3f(0.75,0.86,0.83),a); }
        if (spot.y < -14000. && spot.y > -19000.) { color = mix(vec3f(0.71,0.52,0.42),vec3f(0.92,0.87,0.72),a); }
      }
      if (spot.y > 30000.) { color = mix(vec3f(0.31,0.36,0.39),vec3f(0.69,0.63,0.54),a); }
      if (spot.y > 3000. && spot.y < 8000.) { color = mix(vec3f(0.42,0.13,0.07),vec3f(0.49,0.52,0.55),a); }
      if (build != BLOCK && kind.y != 30u && kind.y != 25u && spot.x > 23000. && spot.x < 30000.) { color = vec3f(0.62,0.61,0.57)+0.29*vec3f(a,b,1.-a); }
      if (spot.y < -31000.) { color = select(vec3f(0.89,0.84,0.7),vec3f(0.68,0.25,0.12),a<0.24); }
    }
  }
  if (pacific_special) {
    wall.w = -f32(kind.y);
    if (kind.y == 38u && tall == 3. && half.x > 8.) {
      if (n.z > 0.5) { wall.w = -41.; }
      if (n.z < -0.5) { wall.w = -42.; }
    }
  }
  var ground = vec2f(0.0);
  if (!PACIFIC && !FAR && !roof && (build == SHED || build == BARN)) {
    // From left to right along the wall, as it is seen from outside.
    let along = vec2f(facing.z, -facing.x) * wall.x * 0.5;
    let middle = place.xz + facing.xz * select(half.x, half.y, abs(n.z) > 0.5);
    ground = vec2f(ground_height(place_of(vec3f(middle.x - along.x, 0.0, middle.y - along.y))),
      ground_height(place_of(vec3f(middle.x + along.x, 0.0, middle.y + along.y)))) - place.y - frame.eye.y;
    // A street and its pavement lie this much over it.
    ground = clamp(ground + 0.35, vec2f(0.0), vec2f(4.0));
  }
  return V(frame.view_proj * vec4f(p, 1.0), p, facing, uv, wall, build, color, vec4f(open_sun_light(p) * lit, lit), rise / max(half.y, 0.1), ground, extra);
}

fn band(v: f32, middle: f32, half: f32, soft: f32) -> f32 { return clamp((half - abs(v - middle)) / soft + 0.5, 0.0, 1.0); }

// The sill is in front of the curtains. Its contents must obscure both the room
// light and the fabric, while reflections stay on the outer surface of the glass.
fn sill_objects(p: vec2f, seed: f32, wide: f32) -> vec4f {
  let clay = vec3f(0.38,0.115,0.048);
  let glaze = vec3f(0.045,0.20,0.215);
  let pot = select(clay,glaze,fract(11.*seed)>0.55);
  let x = abs(p.x);
  let lip = band(p.y,0.155,0.018,wide)*band(x,0.,0.122,wide);
  let body = band(p.y,0.075,0.075,wide)*band(x,0.,0.081+0.16*p.y,wide);
  let light = 1.-0.46*smoothstep(0.,0.11,x);
  var color = pot*(light+0.24*lip-0.27*band(p.y,0.129,0.009,wide));
  var mask = max(lip,body);
  let h = (p.y-0.16)/(0.69+0.57*fract(seed*27.));
  let stem = band(p.x-0.065*h,0.,0.009,wide)*band(h,0.135,0.135,wide);
  let leaf = vec2f((p.x-0.065*h)/(0.73+0.52*fract(seed*21.)),h);
  // A pair of broad low leaves and a smaller pair higher up the stem.
  let offset = abs(leaf.x)-0.081;
  let rise = leaf.y-0.52*abs(leaf.x)-0.055-0.18*leaf.x;
  let blade = band(offset,0.,0.088,wide);
  let low = band(rise,0.,max(0.,0.047-5.8*offset*offset),wide)*blade;
  let high = band(rise-0.11,0.,max(0.,0.035-6.*offset*offset),wide)*blade;
  let green = max(stem,max(low,high));
  color = mix(color,vec3f(0.052,0.18,0.036)*(0.76+high*0.65+leaf.x),green);
  return vec4f(color,max(mask,green));
}

// Vertical distance to the roof, including the rake on the two gable ends.
fn house_clearance(wall: V) -> f32 {
  let end = wall.build == HOUSE && (wall.wall.z == -3. || wall.wall.z == -4. || wall.wall.z == -7.);
  let run = min(wall.at.x, wall.wall.x - wall.at.x);
  return wall.wall.y - wall.at.y + select(0., wall.pitch * run, end);
}

// The wall of a workshop or a warehouse, bay by bay: roller doors, doors for people with a lamp over them, windows
// high up, a painted band under the eaves, downpipes, and a foot that has been splashed all winter.
struct Works { paint: vec3f, glass: f32, glow: f32, lit: f32 }

// `ends` is how far the ground stands over the bottom of the wall at either end.
fn works_wall(at: vec2f, size: vec2f, ends: vec2f, metal: vec3f, seed: i32, wide: f32) -> Works {
  let bays = max(round(size.x / 6.0), 2.0);
  let pitch = size.x / bays;
  let bay = floor(at.x / pitch);
  let x = at.x - (bay + 0.5) * pitch;
  // Doors stand level, where the ground is at the middle of their bay. Snow and splashes follow the ground.
  let sill = mix(ends.x, ends.y, (bay + 0.5) / bays);
  let y = at.y - sill;
  let over = at.y - mix(ends.x, ends.y, at.x / size.x);
  let tall = size.y - sill;
  let own = mixed(vec2i(i32(bay), seed), 751u);
  let kind = chance(own);
  let close = smoothstep(0.30, 0.05, wide);
  let weather = textureSampleLevel(strokes, repeats, at / vec2f(9.0, 23.0), log2(max(wide * 57.0, 1.0))).rg;
  let trim = works_trim(seed);

  // Sheet metal: a fold every hand's breadth, a lap every few metres, streaks from above.
  var paint = metal * (1.0 - 0.13 * band(fract(at.x / 0.30) * 0.30, 0.15, 0.05, wide) * close);
  paint *= 1.0 - 0.14 * band(fract(at.y / 3.1) * 3.1, 0.0, 0.03, wide) * close;
  paint *= 0.90 + 0.22 * weather.r - 0.10 * weather.g;
  paint = mix(paint, trim, band(at.y, size.y - 0.45, 0.24, wide));
  // The splashed part, then the strip of concrete the sheets stand on.
  paint *= mix(vec3f(0.66, 0.62, 0.57), vec3f(1.0), smoothstep(0.4, 1.5 + 1.6 * weather.g, over));
  paint = mix(paint, vec3f(0.215, 0.208, 0.195) * (0.8 + 0.4 * weather.r), 1.0 - smoothstep(0.66 - wide, 0.66 + wide, over));
  let pipe = f32(i32(bay) % 3 == 1) * band(x, 0.16 - pitch * 0.5, 0.065, wide) * step(0.0, at.y);
  paint = mix(paint * (1.0 - 0.4 * f32(i32(bay) % 3 == 1) * band(x, 0.30 - pitch * 0.5, 0.08, wide)), vec3f(0.36, 0.36, 0.35), pipe);

  var out = Works(paint, 0.0, 0.0, 0.0);
  var open = 0.0;
  let middle = size.x < 30.0 && bay == floor(bays * 0.5);
  let door = min(3.9, tall - 0.9);
  if ((kind < 0.30 || middle) && pitch > 4.6 && tall > 3.2) {
    let frame_ = band(x, 0.0, 1.95, wide) * band(y, 0.0, door + 0.20, wide);
    let leaf = band(x, 0.0, 1.75, wide) * band(y, 0.0, door, wide);
    let slat = fract(y / 0.48) * 0.48;
    var sheet = mix(vec3f(0.44, 0.44, 0.42), trim * 1.25, step(0.5, chance(own >> 4u)));
    sheet *= (1.0 - 0.34 * band(slat, 0.0, 0.035, wide)) * (0.86 + 0.14 * slat / 0.48);
    sheet *= mix(0.62, 1.0, smoothstep(0.0, 0.9, y));
    out.paint = mix(mix(out.paint, trim * 0.55, frame_), sheet, leaf);
    out.glass = leaf * band(y, 1.68, 0.17, wide) * band(abs(x), 0.70, 0.36, wide);
    out.glow = 0.5 * step(0.45, chance(own >> 7u));
    // Steel posts that keep the lorries off the frame.
    let post = band(abs(x), 2.16, 0.10, wide) * band(y, 0.0, 1.05, wide);
    out.paint = mix(out.paint, mix(vec3f(0.60, 0.36, 0.02), vec3f(0.03), band(fract(y / 0.42) * 0.42, 0.10, 0.10, wide)), post);
    open = frame_;
  } else if (kind < 0.46) {
    let frame_ = band(x, 0.0, 0.62, wide) * band(y, 0.0, 2.24, wide);
    let leaf = band(x, 0.0, 0.50, wide) * band(y, 0.0, 2.12, wide);
    out.paint = mix(mix(out.paint, vec3f(0.40, 0.39, 0.37), frame_), trim * 0.9, leaf);
    out.paint = mix(out.paint, vec3f(0.42), band(x, 0.36, 0.05, wide) * band(y, 1.02, 0.07, wide));
    let pane = band(x, -0.04, 0.17, wide) * band(y, 1.58, 0.28, wide);
    let lamp = band(x, 0.0, 0.20, wide) * band(y, 2.62, 0.09, wide);
    out.glass = max(pane, lamp);
    out.glow = mix(0.6, 3.2, lamp);
    let reach = (vec2f(x, y) - vec2f(0.0, 2.1)) / vec2f(1.5, 1.7);
    out.lit = 0.55 * exp(-dot(reach, reach));
    open = frame_;
  } else if (kind < 0.80 && tall > 4.2) {
    let high = tall - 1.55;
    let frame_ = band(x, 0.0, pitch * 0.5 - 0.72, wide) * band(y, high, 0.60, wide);
    let pane = band(x, 0.0, pitch * 0.5 - 0.80, wide) * band(y, high, 0.52, wide);
    let bar = band(fract(x / 1.1 + 0.5) * 1.1, 0.0, 0.05, wide) + band(fract(x / 1.1 + 0.5) * 1.1, 1.1, 0.05, wide);
    out.paint = mix(out.paint, vec3f(0.30, 0.30, 0.29), frame_);
    out.glass = pane * (1.0 - min(bar, 1.0));
    out.glow = 0.55 * step(0.40, chance(own >> 7u));
  } else {
    // A fan behind slats.
    let box = band(x, 0.0, 0.62, wide) * band(y, min(3.1, tall - 1.3), 0.50, wide);
    let slats = band(fract(y / 0.16) * 0.16, 0.0, 0.05, wide);
    out.paint = mix(out.paint, vec3f(0.17, 0.17, 0.165) * (1.0 - 0.5 * slats), box);
  }
  // Snow the wind has left against the foot. The doors are kept clear.
  let drift = land.look.w * (0.16 + 0.62 * weather.g * weather.g + 0.16 * sin(at.x * 0.37 + f32(seed))) * (1.0 - open);
  let snow = clamp((drift - over) / max(wide, 0.04) + 0.5, 0.0, 1.0) * step(0.02, drift);
  out.paint = mix(out.paint, SNOW * 0.90, snow);
  return out;
}

// Extract an unbiased 8-bit float in [0, 1] from any bit offset of a 32-bit hash (unlike chance(h >> N), which needs 24 bits).
fn hash_f(h: u32, shift: u32) -> f32 { return f32((h >> shift) & 255u) / 255.0; }

// Wall colour for Alaska commercial units by material (0 brick, 1 lap siding, 2 corrugated steel, 3 rendered block).
fn shop_wall_base(mat: u32, a: f32, b: f32) -> vec3f {
  let tone = 0.88 + 0.24 * b;
  switch (mat & 3u) {
    case 0u: {
      // Alaskan commercial brick: deep kiln clay-red, weathered russet-brown, cool buff brick, dark clinker (calibrated for dusk sun).
      switch (min(u32(a * 4.0), 3u)) {
        case 0u: { return vec3f(0.168, 0.074, 0.070) * tone; }
        case 1u: { return vec3f(0.142, 0.084, 0.076) * tone; }
        case 2u: { return vec3f(0.265, 0.215, 0.175) * tone; }
        default: { return vec3f(0.118, 0.080, 0.074) * tone; }
      }
    }
    case 1u: {
      // Alaskan timber lap / board-and-batten siding: cedar, spruce green, slate blue, weathered cream, barn red.
      switch (min(u32(a * 5.0), 4u)) {
        case 0u: { return vec3f(0.235, 0.152, 0.098) * tone; }
        case 1u: { return vec3f(0.125, 0.175, 0.145) * tone; }
        case 2u: { return vec3f(0.155, 0.205, 0.255) * tone; }
        case 3u: { return vec3f(0.455, 0.435, 0.375) * tone; }
        default: { return vec3f(0.215, 0.082, 0.074) * tone; }
      }
    }
    case 2u: {
      // Corrugated steel cladding: galvanized grey, dark charcoal, slate blue, spruce metal, warm bronze.
      switch (min(u32(a * 5.0), 4u)) {
        case 0u: { return vec3f(0.335, 0.345, 0.355) * tone; }
        case 1u: { return vec3f(0.135, 0.145, 0.155) * tone; }
        case 2u: { return vec3f(0.165, 0.215, 0.255) * tone; }
        case 3u: { return vec3f(0.145, 0.205, 0.175) * tone; }
        default: { return vec3f(0.245, 0.215, 0.180) * tone; }
      }
    }
    default: {
      // Rendered concrete block / stucco: warm cream, sand, pale stone, soft sage, muted ochre.
      switch (min(u32(a * 5.0), 4u)) {
        case 0u: { return vec3f(0.475, 0.445, 0.385) * tone; }
        case 1u: { return vec3f(0.395, 0.370, 0.325) * tone; }
        case 2u: { return vec3f(0.415, 0.410, 0.395) * tone; }
        case 3u: { return vec3f(0.275, 0.315, 0.275) * tone; }
        default: { return vec3f(0.365, 0.310, 0.235) * tone; }
      }
    }
  }
}

// Multi-layer parallax shop interior (shelves, counter, warm hanging lamps, posters, half-drawn blinds, OPEN sign)
// clipped cleanly to the bay jambs so stock shifts realistically as you drive past without bleeding between shops.
struct ShopInside { color: vec3f, glow: f32 }

fn shop_interior(
  shop_bay: f32,
  y: f32,
  ray: vec2f,
  shop_id: u32,
  bay_idx: i32,
  seed_y: i32,
  entry: bool,
  wide: f32,
  dusk: f32,
) -> ShopInside {
  let detail = 1.0 - smoothstep(0.10, 0.18, wide);
  let near_d = 1.0 - smoothstep(0.03, 0.09, wide);
  let accent = shop_accent(shop_id);
  let bay_h = mixed(vec2i(bay_idx, seed_y), 761u);
  let r0 = chance(bay_h);
  let r1 = chance(bay_h >> 7u);

  // Depth Plane 3 (back wall, 2.05 m inside): warm plaster/wood wall, shelving or menu board, hanging pendant lamps.
  let back = vec2f(shop_bay, y) + ray * 2.05;
  let in_room = band(back.x, 1.8, 1.72, wide) * band(back.y, 1.55, 1.35, wide);
  let warm_shop = (shop_id == 1u || shop_id == 4u || shop_id == 7u || shop_id == 8u || shop_id == 13u);
  var wall_c = select(vec3f(0.28, 0.27, 0.24), vec3f(0.38, 0.26, 0.15), warm_shop);
  // Back wall shelving rows or menu board.
  let shelf_row = fract((back.y - 0.55) / 0.42) * 0.42;
  let shelf_bar = band(shelf_row, 0.04, 0.035, wide) * step(0.55, back.y) * step(back.y, 2.25);
  let item_col = floor(back.x / 0.24);
  let item_h = mixed(vec2i(i32(item_col) + i32(shop_id) * 17, i32(floor(back.y / 0.42))), 762u);
  let item_c = mix(accent * 1.4 + vec3f(0.12), vec3f(0.52, 0.42, 0.22), chance(item_h));
  let stock = band(shelf_row, 0.21, 0.14 * (0.55 + 0.45 * chance(item_h >> 4u)), wide)
            * band(fract(back.x / 0.24) * 0.24, 0.12, 0.085, wide)
            * step(0.55, back.y) * step(back.y, 2.20);
  if (shop_id == 3u) {
    // LAUNDRY: row of stainless round-door washers along the back wall.
    let mach_x = fract(back.x / 0.78) * 0.78 - 0.39;
    let body = band(back.y, 1.05, 0.52, wide) * band(mach_x, 0.0, 0.34, wide);
    let drum = 1.0 - smoothstep(0.17, 0.21 + wide, length(vec2f(mach_x, back.y - 1.08)));
    wall_c = mix(wall_c, vec3f(0.52, 0.54, 0.56), body);
    wall_c = mix(wall_c, vec3f(0.06, 0.08, 0.10), drum);
  } else if (warm_shop) {
    // Coffee / Bakery / Pizza / Deli / Books: wood wainscot + dark menu board or bookshelves.
    let board = band(back.y, 1.92, 0.38, wide) * band(back.x, 1.8, 1.15, wide);
    let chalk = band(fract(back.y / 0.13) * 0.13, 0.065, 0.02, wide) * band(back.x, 1.8, 0.92, wide) * board;
    wall_c = mix(wall_c, vec3f(0.18, 0.10, 0.05), step(back.y, 1.05));
    wall_c = mix(wall_c, vec3f(0.05, 0.06, 0.055), board);
    wall_c = mix(wall_c, vec3f(0.75, 0.68, 0.52), chalk * near_d);
    if (shop_id == 7u) {
      wall_c = mix(mix(wall_c, vec3f(0.16, 0.10, 0.05), shelf_bar), item_c, stock);
    }
  } else {
    wall_c = mix(mix(wall_c, vec3f(0.18, 0.18, 0.17), shelf_bar), item_c, stock);
  }
  var col = wall_c * in_room;

  // Depth Plane 2 (mid counter / display racks, 0.92 m inside).
  let mid = vec2f(shop_bay, y) + ray * 0.92;
  let mid_in = band(mid.x, 1.8, 1.48, wide);
  let counter_h = 0.96 + 0.22 * r0;
  let counter = mid_in * (1.0 - smoothstep(counter_h - wide, counter_h + wide, mid.y)) * step(0.35, mid.y);
  let counter_top = mid_in * band(mid.y, counter_h, 0.045, wide);
  var counter_c = select(accent * 0.65 + vec3f(0.08), vec3f(0.24, 0.14, 0.07), warm_shop);
  if (shop_id == 5u || shop_id == 11u) {
    // TYRES / AUTO PARTS: dark stacked tyre silhouettes behind the glass.
    let tyre_col = abs(fract(mid.x / 0.85) * 0.85 - 0.425);
    let tyre_rib = band(fract(mid.y / 0.26) * 0.26, 0.13, 0.10, wide);
    let stack = band(tyre_col, 0.0, 0.30, wide) * step(mid.y, 1.65) * step(0.45, mid.y);
    col = mix(col, vec3f(0.032, 0.034, 0.038) * (0.75 + 0.45 * tyre_rib), stack);
  } else if (!entry) {
    col = mix(col, counter_c, counter);
    col = mix(col, vec3f(0.54, 0.48, 0.38), counter_top);
    // Display merchandise sitting on the counter / window plinth.
    let prop_x = fract(mid.x / 0.62) * 0.62 - 0.31;
    let prop_h = 0.20 + 0.28 * chance(mixed(vec2i(i32(floor(mid.x / 0.62)), seed_y), 763u));
    let prop_box = mid_in * band(prop_x, 0.0, 0.16, wide) * band(mid.y, counter_h + prop_h * 0.5, prop_h * 0.5, wide);
    col = mix(col, mix(accent * 1.6 + vec3f(0.15), vec3f(0.62, 0.55, 0.42), r1), prop_box * 0.85);
  }

  // Hanging warm pendant lamps (at depth 1.15 m) casting cosy golden light pools inside the shop.
  let lamp_p = vec2f(shop_bay, y) + ray * 1.15;
  let lamp_x = fract((lamp_p.x - 0.3) / 1.5) * 1.5 - 0.75;
  let shade_d = length(vec2f(lamp_x, (lamp_p.y - 2.18) * 1.45));
  let shade = (1.0 - smoothstep(0.13, 0.17 + wide, shade_d)) * step(lamp_p.y, 2.24);
  let bulb = 1.0 - smoothstep(0.05, 0.09 + wide, length(vec2f(lamp_x, lamp_p.y - 2.11)));
  let cord = band(lamp_x, 0.0, 0.014, wide) * step(2.22, lamp_p.y) * step(lamp_p.y, 2.68);
  let ceiling_strip = band(lamp_p.y, 2.52, 0.065, wide) * band(lamp_p.x, 1.8, 1.35, wide);
  col = mix(col, vec3f(0.08, 0.07, 0.06), max(cord, shade * 0.85) * near_d);
  let pool = exp(-dot(vec2f(lamp_x * 0.85, (lamp_p.y - 1.55) * 0.65), vec2f(lamp_x * 0.85, (lamp_p.y - 1.55) * 0.65)));

  // Depth Plane 1 (just behind glass, 0.24 m): half-drawn blinds, window poster, or glowing neon OPEN sign.
  let front_p = vec2f(shop_bay, y) + ray * 0.24;
  var blind_mask = 0.0;
  if (!entry && r0 > 0.62) {
    let blind_y = 2.02 + 0.34 * r1;
    let slats = 0.84 + 0.16 * band(fract(front_p.y / 0.055) * 0.055, 0.027, 0.012, wide);
    blind_mask = smoothstep(blind_y - wide, blind_y + wide, front_p.y) * step(front_p.y, 2.62) * band(front_p.x, 1.8, 1.34, wide);
    col = mix(col, vec3f(0.56, 0.52, 0.44) * slats, blind_mask * 0.92);
  }
  if (!entry && r1 > 0.48) {
    // Small framed poster / notice taped in the lower corner of the shop window.
    let px = select(0.92, 2.68, r0 > 0.5);
    let poster = band(front_p.x, px, 0.28, wide) * band(front_p.y, 1.24, 0.36, wide);
    let p_band = band(front_p.y, 1.44, 0.09, wide) * poster;
    col = mix(col, vec3f(0.76, 0.72, 0.62), poster * near_d);
    col = mix(col, accent * 1.45, p_band * near_d);
  }

  // Warm interior glow: clear daylight warmth, rich golden interior at dusk/night without blowing out shelves/counters.
  var glow = (0.14 + 0.52 * dusk) * (0.35 + 0.65 * pool) * (1.0 - 0.72 * blind_mask);
  // Bright bulb filaments & ceiling light strips add subtle emissive bloom via col boost + glow.
  let fixture = max(bulb * 1.6, ceiling_strip * 0.75);
  col += vec3f(1.25, 0.96, 0.55) * fixture * (0.55 + 0.75 * dusk);
  glow += (0.20 + 0.45 * dusk) * fixture;

  // Glowing red-amber "OPEN" sign hung inside the window beside the door (only evaluated very close where letters resolve).
  if (!entry && r0 < 0.55 && wide < 0.08) {
    let sign_box = band(front_p.x, 1.8, 0.34, wide) * band(front_p.y, 1.66, 0.14, wide);
    let sign_in = band(front_p.x, 1.8, 0.30, wide) * band(front_p.y, 1.66, 0.11, wide);
    if (sign_box > 0.01 && near_d > 0.01) {
      let letters = shop_word(16u, front_p - vec2f(1.50, 1.55), vec2f(0.60, 0.22), wide);
      col = mix(col, vec3f(0.03, 0.025, 0.03), sign_box * near_d);
      col = mix(col, vec3f(1.45, 0.26, 0.08), letters * sign_in * near_d);
      glow = max(glow, letters * sign_in * near_d * (0.85 + 1.45 * dusk));
    }
  }
  return ShopInside(col * detail, glow * detail);
}

// Cheap flat-gradient shop room impression for mid/far glass pixels (>= ~130 m or outside SHOP pipeline; 0 texture reads).
fn shop_flat_room(y: f32, shop_id: u32, dusk: f32) -> ShopInside {
  let warm = (shop_id == 1u || shop_id == 4u || shop_id == 7u || shop_id == 8u || shop_id == 13u);
  let top_lit = smoothstep(0.8, 2.5, y);
  let base = select(vec3f(0.18, 0.17, 0.15), vec3f(0.28, 0.19, 0.11), warm);
  return ShopInside(base * (0.55 + 0.55 * top_lit), (0.14 + 0.34 * dusk) * (0.55 + 0.45 * top_lit));
}

// Procedural shimmering icicles hanging along an awning front lip or doorway header in winter.
fn icicles(u: f32, y_from_top: f32, wide: f32, seed: i32) -> f32 {
  if (land.look.w <= 0.05 || wide > 0.09 || y_from_top < 0.0 || y_from_top > 0.42) { return 0.0; }
  let pitch = 0.13;
  let cell = floor(u / pitch);
  let h = mixed(vec2i(i32(cell), seed), 777u);
  if (chance(h) < 0.32) { return 0.0; }
  let len = 0.10 + 0.28 * chance(h >> 6u);
  let x = fract(u / pitch) * pitch - pitch * 0.5 + (chance(h >> 12u) - 0.5) * 0.035;
  let t = y_from_top / len;
  if (t > 1.0) { return 0.0; }
  let half_w = 0.019 * (1.0 - t);
  let fade = 1.0 - smoothstep(0.035, 0.09, wide);
  return (1.0 - smoothstep(half_w - wide * 0.4, half_w + wide * 0.4, abs(x))) * fade * land.look.w;
}

@fragment fn fs(in: V) -> @location(0) vec4f {
  let v = normalize(in.p);
  let wide = max(max(length(dpdx(in.p)), length(dpdy(in.p))), 0.01);
  let place = place_of(in.p);
  var n = in.n;
  var albedo = in.color;
  var glass = 0.0;
  var warm_glow = 0.0;
  var lamp = vec3f(1.35, 0.88, 0.38);
  var furnishing = vec3f(0.);
  var reveal = 1.;
  var direct = 1.;
  var ambient = 1.;
  var lamplight = 0.;
  var eaves_glow = vec3f(0.);
  let roof = in.wall.z > 0.5;
  let is_shop = !PACIFIC && (in.build == BLOCK || in.build == SHOP_BOARDED);
  let street = is_shop && in.wall.z < -8.;
  let face_side = select(0.0, (-in.wall.z) - 8.0 * floor((-in.wall.z) / 8.0), in.wall.z < 0.0);
  var front: Front;
  if (street) {
    front = front_of(in);
    albedo = shop_wall_base(in.extra >> 4u, in.wall.w, front.own.y);
  }
  if (PACIFIC && in.wall.w == 33.) {
    if (roof || in.wall.x < 70.) { discard; }
    let p = in.at-vec2f(37.,42.);
    let r = length(p);
    let angle = atan2(p.y,p.x);
    let spoke = abs(sin(12.*angle))*r < 3. && r < 35.;
    let rim = abs(r-34.) < 0.8 || abs(r-31.) < 0.35;
    let support = p.y < 0. && abs(abs(p.x)+p.y*0.42) < 1.3;
    let car = abs(r-35.) < 2. && abs(sin(12.*angle))*r < 15.;
    if (!rim && !spoke && !support && !car && r>3.) { discard; }
    albedo = select(vec3f(0.82,0.87,0.91),vec3f(0.85,0.18,0.07),car);
  }
  if (PACIFIC && in.wall.w == 34.) {
    albedo = vec3f(0.08,0.56,0.65);
    if (roof && min(min(in.at.x,23.-in.at.x),min(in.at.y,7.-in.at.y)) < 0.4) { albedo = vec3f(0.9); }
  }
  if (PACIFIC && in.wall.w == 35.) {
    let p = in.at-vec2f(4.5,2.5);
    let star = abs(length(p)-1.5) < 0.15 || abs(p.x*p.y) < 0.2;
    albedo = select(vec3f(0.45,0.04,0.09),vec3f(1.,0.74,0.13),star);
  }
  if (PACIFIC && in.wall.w >= 36.) {
    // A shop's board: a pale border, a round badge and two lines of lettering, in one of five paints.
    let which = in.wall.w - 36.0;
    var paints = array(vec3f(0.035,0.14,0.15), vec3f(0.36,0.060,0.035), vec3f(0.045,0.075,0.17), vec3f(0.60,0.36,0.06), vec3f(0.06,0.15,0.07));
    let ink = vec3f(0.80,0.74,0.60);
    let p = vec2f(in.at.x - in.wall.x * 0.5, in.at.y - 0.75);
    let close = 1.0 - smoothstep(0.03, 0.22, wide);
    let border = 1.0 - band(p.x, 0.0, in.wall.x * 0.5 - 0.06, wide) * band(p.y, 0.0, 0.67, wide);
    let badge = band(length(p - vec2f(0.0, 0.22)), 0.20, 0.045, wide);
    let words = band(p.y, -0.20, 0.055, wide) * band(p.x, 0.0, 0.42, wide) + band(p.y, -0.40, 0.040, wide) * band(p.x, 0.0, 0.26 + 0.12 * which, wide);
    albedo = mix(paints[min(4u, u32(which * 5.0))], ink, clamp(border + badge + words, 0.0, 1.0) * close + 0.22 * (1.0 - close));
  }
  let round = in.build == TANK || in.build == SILO;
  if (in.build >= AWNING && in.build <= CANOPY) {
    let style = in.extra >> 4u;
    let shop_id = in.extra & 15u;
    if (!SHOP) {
      // Lean mid-distance fallback (> 180 m): solid architectural colours, zero lettering or texture reads.
      switch (in.build) {
        case AWNING, SIGNBOARD: { albedo = shop_accent(shop_id) * select(0.85, 1.0, in.build == AWNING); }
        case PARAPET_CAP: { albedo = shop_wall_base(style, in.wall.w, 0.5); }
        case ROOF_UNIT: { albedo = vec3f(0.42, 0.43, 0.44); }
        case SHOP_PROP: { albedo = vec3f(0.18, 0.16, 0.14); }
        default: { albedo = vec3f(0.12, 0.13, 0.14); }
      }
    } else {
    // Close-only 3D commercial & downtown attachments (dedicated SHOP pipeline <= 180 m).
    let close = smoothstep(0.45, 0.04, wide);
    let u = in.at.x;
    let y = in.at.y;
    let dusk = evening();
    switch (in.build) {
      case AWNING: {
        let accent = shop_accent(shop_id);
        let cream = vec3f(0.76, 0.72, 0.63);
        if (style == 0u) {
          // Striped fabric awning with procedural weave modulation (0 texture reads).
          let stripe = band(fract(u / 0.56) * 0.56, 0.28, 0.14, wide);
          let weave = 0.94 + 0.06 * sin(u * 28.0) * cos(y * 28.0);
          albedo = mix(accent * 1.15, cream, stripe * 0.88) * mix(1.0, weave, close);
        } else if (style == 1u) {
          // Standing-seam metal shed awning.
          let seam = band(fract(u / 0.38) * 0.38, 0.19, 0.025, wide);
          albedo = accent * (1.0 - 0.30 * seam * close);
        } else if (style == 2u) {
          // Flat architectural dark-steel canopy with brushed edge lip.
          albedo = vec3f(0.11, 0.12, 0.13);
          let lip = band(y, 0.06, 0.04, wide);
          albedo = mix(albedo, vec3f(0.32, 0.33, 0.34), lip * close);
        } else {
          // Alaskan timber-trimmed metal porch canopy.
          albedo = select(vec3f(0.24, 0.14, 0.075), accent * 0.85, roof);
        }
        // Subtle dark border trim along the bottom valance edge.
        if (!roof) {
          let trim_b = band(y, 0.04, 0.035, wide);
          albedo = mix(albedo, albedo * 0.45, trim_b * close);
          // Glistening winter icicles hanging down across the front valance.
          if (face_side < 1.5 && land.look.w > 0.05) {
            let ic = icicles(u, in.wall.y * 0.35 - y, wide, i32(in.wall.w * 9000.0) + i32(shop_id));
            albedo = mix(albedo, vec3f(0.76, 0.86, 0.96), ic * 0.90);
            glass = max(glass, ic * 0.70);
          }
        }
      }
      case SIGNBOARD: {
        let name_id = in.extra & 31u;
        let sign_style = ((in.extra >> 5u) & 1u) * 2u + u32(in.wall.w > 0.5);
        let accent = shop_accent(name_id);
        let cream = vec3f(0.82, 0.78, 0.68);
        let dark_frame = vec3f(0.065, 0.068, 0.074);
        var bg = accent;
        var ink = cream;
        var backlit = 0.0;
        if (sign_style == 1u) {
          // Warm backlit lightbox signboard (cream panel, deep dark lettering).
          bg = vec3f(0.76, 0.73, 0.64);
          ink = mix(accent * 0.38, vec3f(0.035, 0.04, 0.048), 0.55);
          backlit = 0.56;
        } else if (sign_style == 2u) {
          // Dark slate/navy cabinet with crisp pale gold letters.
          bg = mix(accent * 0.42, vec3f(0.035, 0.048, 0.072), 0.55);
          ink = vec3f(0.90, 0.80, 0.48);
          backlit = 0.34;
        } else if (sign_style == 3u) {
          // Painted cream board with dark timber border and high-contrast darkened shop lettering.
          bg = vec3f(0.76, 0.72, 0.63);
          ink = accent * 0.48 + vec3f(0.015);
          backlit = 0.32;
        } else {
          // Classic painted Alaskan signboard with crisp cream lettering.
          bg = accent * 0.68;
          ink = cream;
          backlit = 0.30;
        }
        let is_blade = in.wall.x < 1.2 && !roof;
        let front_face = !roof && (face_side < 1.5 || (is_blade && face_side > 2.5));
        if (front_face) {
          let bx = min(u, in.wall.x - u);
          let by = min(y, in.wall.y - y);
          let border = 1.0 - smoothstep(0.04, 0.07 + wide, min(bx, by));
          let pin = band(min(bx, by), 0.095, 0.015, wide) * close;
          let text = select(0.28 * band(y, in.wall.y * 0.5, in.wall.y * 0.26, wide), shop_word(name_id, vec2f(u, y), in.wall.xy, wide), wide < 0.22);
          albedo = mix(bg, ink, clamp(text + pin * 0.45, 0.0, 1.0));
          albedo = mix(albedo, dark_frame, border);
          // Warm lightbox or gooseneck lamp wash across the signboard at dusk & night.
          let lamp_wash = 0.55 + 0.45 * exp(-pow((u - in.wall.x * 0.5) / max(in.wall.x * 0.45, 0.5), 2.0));
          eaves_glow += mix(bg, ink, text) * (backlit + 0.35 * text) * (0.12 + 1.15 * dusk) * lamp_wash * (1.0 - border);
        } else {
          albedo = dark_frame;
        }
      }
      case PARAPET_CAP: {
        albedo = shop_wall_base(style, in.wall.w, 0.5);
        if (!roof) {
          let top_flash = band(in.wall.y - y, 0.08, 0.08, wide);
          let cornice = band(y, 0.08, 0.06, wide);
          albedo = mix(albedo, vec3f(0.32, 0.31, 0.29), top_flash * close);
          albedo *= 1.0 - 0.32 * cornice * close;
        } else {
          albedo = vec3f(0.30, 0.30, 0.29);
        }
      }
      case ROOF_UNIT: {
        if (in.extra == 0u) {
          // Galvanized HVAC air-handling unit with recessed louvered intake grille and top fan shroud.
          let seam = band(fract(u / 0.85) * 0.85, 0.0, 0.02, wide) * close;
          albedo = vec3f(0.42, 0.43, 0.44) * (1.0 - 0.24 * seam);
          if (!roof) {
            let grill = band(u, in.wall.x * 0.5, in.wall.x * 0.34, wide) * band(y, in.wall.y * 0.54, in.wall.y * 0.28, wide);
            let slat = band(fract(y / 0.09) * 0.09, 0.045, 0.022, wide);
            albedo = mix(albedo, vec3f(0.08, 0.085, 0.092) * (0.65 + 0.70 * slat), grill * close);
          } else {
            let fan_r = length(in.at - in.wall.xy * 0.5);
            let fan = 1.0 - smoothstep(0.32, 0.38 + wide, fan_r);
            albedo = mix(albedo, vec3f(0.08, 0.085, 0.09), fan * close);
          }
        } else if (in.extra == 1u) {
          // Galvanized exhaust vent stack with cylindrical normal shading and rain cap.
          if (!roof) {
            let t = u / max(in.wall.x, 0.1) * 2.0 - 1.0;
            n = normalize(n - vec3f(-n.z, 0.0, n.x) * t * 0.45);
          }
          albedo = vec3f(0.48, 0.50, 0.52);
          let collar = band(in.wall.y - y, 0.18, 0.06, wide);
          albedo = mix(albedo, vec3f(0.10, 0.11, 0.12), collar * close);
        } else if (in.extra == 2u) {
          // Roof access hatch.
          albedo = vec3f(0.24, 0.25, 0.26);
          let rim = band(in.wall.y - y, 0.05, 0.05, wide);
          albedo = mix(albedo, vec3f(0.42, 0.43, 0.44), rim * close);
        } else {
          // Steel roof access ladder: twin side rails + horizontal rungs.
          let rail = max(band(u, 0.06, 0.04, wide), band(u, in.wall.x - 0.06, 0.04, wide));
          let rung = band(fract(y / 0.32) * 0.32, 0.16, 0.03, wide);
          albedo = mix(vec3f(0.12, 0.13, 0.14), vec3f(0.34, 0.36, 0.38), max(rail, rung));
        }
      }
      case SHOP_PROP: {
        switch (in.extra) {
          case 0u: {
            // Litter bin: dark steel frame + warm vertical cedar slats + hooded slot.
            let slat = band(fract(u / 0.09) * 0.09, 0.045, 0.032, wide);
            let slot = band(y, in.wall.y - 0.16, 0.08, wide) * band(u, in.wall.x * 0.5, in.wall.x * 0.34, wide);
            albedo = mix(vec3f(0.06, 0.065, 0.07), vec3f(0.22, 0.13, 0.065), slat * step(y, in.wall.y - 0.24));
            albedo = mix(albedo, vec3f(0.02, 0.02, 0.025), slot * close);
          }
          case 1u, 8u: {
            // Wooden sidewalk bench (seat & backrest slats on dark iron legs).
            let plank = band(fract(y / 0.11) * 0.11, 0.055, 0.042, wide);
            let end_iron = max(band(u, 0.08, 0.06, wide), band(u, in.wall.x - 0.08, 0.06, wide));
            albedo = mix(vec3f(0.06, 0.065, 0.07), vec3f(0.26, 0.155, 0.080) * (0.85 + 0.15 * plank), (1.0 - end_iron) * step(0.18, y));
            if (roof) { albedo = vec3f(0.26, 0.155, 0.080); }
          }
          case 2u: {
            // Alaskan white/blue "ICE" chest merchandiser outside Tackle & Bait / Dry Goods.
            albedo = vec3f(0.76, 0.78, 0.80);
            if (!roof) {
              let stripe = band(y, 0.26, 0.16, wide);
              albedo = mix(albedo, vec3f(0.055, 0.185, 0.385), stripe);
              if (face_side < 1.5) {
                let ice_txt = shop_word(17u, vec2f(u, y - 0.48), vec2f(in.wall.x, in.wall.y - 0.56), wide);
                albedo = mix(albedo, vec3f(0.045, 0.165, 0.425), ice_txt);
                let latch = band(u, in.wall.x * 0.5, 0.16, wide) * band(y, in.wall.y - 0.18, 0.035, wide);
                albedo = mix(albedo, vec3f(0.22, 0.24, 0.26), latch * close);
              }
            }
          }
          case 3u: {
            // Galvanized steel bicycle rack hoops.
            let hoop = band(fract(u / 0.48) * 0.48, 0.24, 0.045, wide);
            let top_bar = band(y, in.wall.y - 0.05, 0.05, wide);
            let foot_bar = band(y, 0.05, 0.05, wide);
            albedo = mix(vec3f(0.08, 0.085, 0.09), vec3f(0.52, 0.54, 0.56), max(hoop, max(top_bar, foot_bar)));
          }
          case 4u: {
            // Stacked black rubber tyres at the tyre / auto parts shop.
            if (!roof) {
              let t = u / max(in.wall.x, 0.1) * 2.0 - 1.0;
              n = normalize(n - vec3f(-n.z, 0.0, n.x) * t * 0.52);
              let tyre_gap = band(fract(y / 0.25) * 0.25, 0.0, 0.025, wide);
              let tread = band(fract(u / 0.08) * 0.08, 0.04, 0.018, wide) * close;
              albedo = vec3f(0.028, 0.030, 0.034) * (1.0 - 0.65 * tyre_gap) * (0.85 + 0.30 * tread);
            } else {
              let r = length(in.at - in.wall.xy * 0.5) / max(min(in.wall.x, in.wall.y) * 0.5, 0.1);
              albedo = select(vec3f(0.016, 0.017, 0.020), vec3f(0.035, 0.037, 0.042), r > 0.48);
            }
          }
          case 6u: {
            // 5-gallon winter grit / rock-salt bucket with rim, wire bail and grey-brown grit inside the top.
            if (!roof) {
              let t = u / max(in.wall.x, 0.1) * 2.0 - 1.0;
              n = normalize(n - vec3f(-n.z, 0.0, n.x) * t * 0.50);
              let bucket_c = select(vec3f(0.58, 0.34, 0.045), vec3f(0.06, 0.17, 0.34), in.wall.w > 0.5);
              let rim = band(y, in.wall.y - 0.035, 0.035, wide);
              let band_r = band(y, in.wall.y - 0.10, 0.018, wide);
              albedo = mix(bucket_c, bucket_c * 1.25 + vec3f(0.04), max(rim, band_r) * close);
            } else {
              let r = length(in.at - in.wall.xy * 0.5) / max(min(in.wall.x, in.wall.y) * 0.5, 0.1);
              let grit_speck = chance(mixed(vec2i(floor(in.at * 24.0)), 791u));
              let grit = mix(vec3f(0.16, 0.15, 0.13), vec3f(0.34, 0.31, 0.27), grit_speck);
              let rim_c = select(vec3f(0.62, 0.38, 0.06), vec3f(0.08, 0.20, 0.38), in.wall.w > 0.5);
              albedo = select(grit, rim_c, r > 0.78);
            }
          }
          case 7u: {
            // Snow shovel scoop blade leaning against the wall: blue/red poly scoop with steel wear-lip and snow dusting.
            let blade_c = select(vec3f(0.06, 0.18, 0.40), vec3f(0.42, 0.075, 0.045), in.wall.w > 0.5);
            let lip = band(y, 0.035, 0.035, wide);
            let rib = band(abs(u - in.wall.x * 0.5), 0.09, 0.018, wide) * close;
            albedo = mix(blade_c * (0.90 + 0.16 * rib), vec3f(0.48, 0.50, 0.52), lip * close);
            if (land.look.w > 0.05 && !roof) {
              let dusted = smoothstep(0.18, 0.03, y) * 0.42 * land.look.w;
              albedo = mix(albedo, SNOW * 0.90, dusted);
            }
          }
          case 9u: {
            // Snow shovel wooden shaft and dark moulded D-grip handle at top.
            let grip = step(in.wall.y - 0.17, y);
            let hole = band(u, in.wall.x * 0.5, 0.025, wide) * band(y, in.wall.y - 0.085, 0.035, wide);
            albedo = mix(vec3f(0.34, 0.22, 0.11), vec3f(0.06, 0.065, 0.072), grip);
            albedo = mix(albedo, vec3f(0.02, 0.02, 0.025), hole * grip * close);
          }
          default: {
            // Dark slatted timber/steel alley gate between split shop bays.
            let slat = band(fract(u / 0.14) * 0.14, 0.07, 0.052, wide);
            let rail = max(band(y, 0.45, 0.06, wide), band(y, in.wall.y - 0.42, 0.06, wide));
            albedo = mix(vec3f(0.035, 0.035, 0.038), vec3f(0.115, 0.095, 0.078), slat);
            albedo = mix(albedo, vec3f(0.06, 0.062, 0.068), rail);
          }
        }
      }
      default: {
        // CANOPY: downtown lobby entrance canopy with brushed steel fascia & warm glowing downlights.
        albedo = vec3f(0.11, 0.12, 0.135);
        if (!roof) {
          let trim_hi = band(y, in.wall.y - 0.06, 0.04, wide);
          let trim_lo = band(y, 0.05, 0.04, wide);
          albedo = mix(albedo, vec3f(0.46, 0.47, 0.49), max(trim_hi, trim_lo) * close);
          // Warm under-canopy downlight glow visible along the lower soffit edge.
          let soffit_band = band(y, 0.02, 0.04, wide);
          eaves_glow += vec3f(1.25, 0.88, 0.44) * soffit_band * (0.28 + 1.2 * dusk);
        }
      }
    }
    }
  } else if (round) {
    // One of the narrow ends of several boxes that make it: lit as the round thing they stand for.
    if (!roof) { n = normalize(n - vec3f(-n.z, 0.0, n.x) * (in.at.x / max(in.wall.x, 0.1) * 2.0 - 1.0) * 0.27); }
    albedo *= 0.92 + 0.08 * step(0.12, fract(in.at.y / 2.4));
  } else if (roof) {
    let grain = textureSampleLevel(strokes, repeats, in.at / 19.0, log2(max(wide * 27.0, 1.0))).rg;
    albedo *= 0.78 + 0.44 * grain.r;
    if (in.build == HOUSE) {
      // Standing-seam metal roofs (~35% in Alaska, to shed snow) or layered asphalt shingle courses.
      let close = 1.0 - smoothstep(0.06, 0.32, wide);
      let overhang = select(0.45, 0.0, FAR);
      let rim = min(min(in.at.x + overhang, in.wall.x + overhang - in.at.x), in.wall.y + overhang - in.at.y);
      if (in.wall.w > 0.65) {
        let seam = band(fract(in.at.x / 0.46) * 0.46, 0.23, 0.03, wide);
        albedo = mix(albedo, vec3f(0.10, 0.135, 0.115), 0.35) * (1.0 - 0.24 * seam * close);
      } else if (RICH) {
        let course = floor(in.at.y / 0.24);
        let row_line = band(fract(in.at.y / 0.24) * 0.24, 0.0, 0.025, wide);
        let tab = band(fract((in.at.x + course * 0.18) / 0.36) * 0.36, 0.0, 0.015, wide);
        let tab_tone = 0.92 + 0.16 * chance(mixed(vec2i(i32(floor((in.at.x + course * 0.18) / 0.36)), i32(course)), 723u));
        albedo *= mix(1.0, tab_tone * (1.0 - 0.28 * row_line - 0.14 * tab), close);
      }
      // Folded edge flashing and narrow weather streaks at the drip line.
      let drip = band(rim,0.065,0.065,wide);
      let stain = band(rim,0.26,0.12,wide)*(0.35+grain.g);
      albedo *= 1.+close*(0.48*drip-0.24*stain);
      // Crisp ridge cap and eaves fascia edge.
      let ridge_edge = band(in.at.y, 0.0, 0.16, wide) * close;
      albedo = mix(albedo, albedo * 0.65, ridge_edge);
      if (!FAR && land.look.w > 0.0) {
        // Roll the light over the snow at the drip line. Keep a narrow strip of flashing exposed.
        let edge = 1.0 - smoothstep(0.04, 0.28 + wide, rim);
        let roll = edge * land.look.w * (1.0 - smoothstep(0.12, 0.55, wide));
        n = normalize(n - vec3f(0.0, 0.52 * roll, 0.0));
        albedo = mix(albedo, SNOW * (0.94 - 0.24 * edge), land.look.w * smoothstep(0.02, 0.10 + wide, rim));
      }
    }
    if (in.build == SHED || in.build == HANGAR || in.build == BARN) { albedo *= 1.0 - 0.18 * band(fract(in.at.x / 1.2) * 1.2, 0.6, 0.1, wide) * min(1.0, 0.4 / wide); }
    if ((in.build == BLOCK || in.build == SHOP_BOARDED || in.build == TOWER) && wide < 3.0) {
      // Plant on the roof, and the parapet round it.
      let cell = floor(in.at / 7.0);
      let r = mixed(vec2i(cell) + i32(in.wall.w * 9000.0), 710u);
      let box = band(fract(in.at.x / 7.0) * 7.0, 3.5, 1.3, wide) * band(fract(in.at.y / 7.0) * 7.0, 3.5, 0.9, wide) * step(chance(r), 0.22);
      albedo = mix(albedo, vec3f(0.33, 0.34, 0.34), box);
      let edge = min(in.at, in.wall.xy - in.at);
      let rim = min(edge.x, edge.y);
      albedo = mix(albedo, vec3f(0.45, 0.44, 0.42), band(rim, 0.14, 0.14, wide));
      albedo *= 1.0 - 0.38 * band(rim, 0.39, 0.11, wide);
    }
  } else if (wide < 2.5) {
    let fade = smoothstep(2.5, 0.8, wide);
    let close = smoothstep(0.45, 0.04, wide);
    let u = in.at.x;
    let y = in.at.y;
    if (in.build == TOWER || in.build == BLOCK || in.build == SHOP_BOARDED) {
      if (!PACIFIC && y < 0.0) {
        // Plain poured concrete foundation running down to grade where the land falls away below street floor.
        let joint = band(fract(u / 1.8) * 1.8, 0.0, 0.022, wide) * close;
        let tie = band(fract(u / 0.9) * 0.9, 0.45, 0.022, wide) * band(fract((-y) / 0.65) * 0.65, 0.32, 0.022, wide) * close;
        let seam = band(y, -0.02, 0.035, wide) * close;
        albedo = vec3f(0.245, 0.240, 0.228) * (0.90 + 0.10 * smoothstep(-3.0, 0.0, y)) * (1.0 - 0.18 * joint - 0.12 * tie - 0.24 * seam);
      } else {
      let floors = select(3.4, 3.7, in.build == TOWER);
      let up = fract(y / floors) * floors;
      let top = step(y, in.wall.y - 0.75) * step(0.55, y);
      // Look past the jamb and lintel to the pane set back in the opening.
      let ray = vec2f(dot(v.xz, vec2f(n.z, -n.x)), v.y) / max(0.18, -dot(v, n));
      let inset = ray * select(0.15, 0.18, in.build == TOWER);
      let pane_up = up + inset.y;
      let dusk = evening();
      if (in.build == TOWER) {
        let style = tower_sort(in.wall.w);
        let crown_floor = y > in.wall.y - 4.1 && in.wall.y > 14.0;
        let lobby_floor = y < 4.5;
        // Subtle architectural panel joints & weather streaks (only sampled when close).
        if (close > 0.01) {
          let t_weather = textureSampleLevel(strokes, repeats, vec2f(u / 9.0, y / 27.0) + in.wall.w, log2(max(wide * 37.0, 1.0))).rg;
          albedo *= 0.90 + 0.20 * t_weather.r;
        }
        if (lobby_floor) {
          // Ground-floor double-height illuminated lobby colonnade with heavy stone/steel piers & recessed glass doors.
          let bay_w = 4.4;
          let bx = fract(u / bay_w) * bay_w;
          let pier_w = 0.56;
          let opening = band(bx, bay_w * 0.5, bay_w * 0.5 - pier_w, wide) * band(y, 2.20, 1.95, wide);
          let lob_inset = ray * 0.32;
          let pane = band(bx + lob_inset.x, bay_w * 0.5, bay_w * 0.5 - pier_w, wide) * band(y + lob_inset.y, 2.20, 1.95, wide);
          let transom = band(y, 3.15, 0.06, wide) * close;
          let mullion = band(bx, bay_w * 0.5, 0.055, wide) * close;
          // Darker dressed granite/stone podium piers with crisp plinth.
          albedo = mix(albedo * 0.72 + vec3f(0.05), vec3f(0.18, 0.18, 0.175), step(y, 0.45));
          glass = min(opening, pane) * (1.0 - max(transom, mullion));
          albedo *= 1.0 - 0.65 * (opening - glass);
          // Warm glowing lobby interior: reception wall, ceiling coffers & warm golden downlights visible day & night.
          let l_back = vec2f(bx, y) + ray * 1.9;
          let l_ceil = smoothstep(3.0, 3.85, l_back.y);
          let l_col = band(fract(l_back.x / 2.2) * 2.2, 1.1, 0.18, wide);
          let l_desk = band(l_back.x, bay_w * 0.5, 1.05, wide) * step(l_back.y, 1.15);
          furnishing = mix(vec3f(0.42, 0.34, 0.24) * (1.0 - 0.35 * l_col), vec3f(0.16, 0.10, 0.06), l_desk) * (1.0 - 0.4 * l_ceil);
          warm_glow = (0.32 + 0.85 * dusk) * (0.55 + 0.85 * l_ceil);
          // Warm spill on the lobby piers under the entrance canopy.
          let spill = smoothstep(4.5, 2.8, y) * (1.0 - opening);
          lamplight = max(lamplight, (0.14 + 0.55 * dusk) * spill);
        } else if (crown_floor) {
          // Distinct top/crown mechanical floor: cornice band, dark louvered mechanical screens or executive crown glazing.
          let belt = band(y, in.wall.y - 4.05, 0.22, wide);
          albedo = mix(albedo, albedo * 0.72 + vec3f(0.08), belt * close);
          let fin = band(fract(u / 3.6) * 3.6, 0.0, 0.28, wide);
          let vent_band = band(y, in.wall.y - 2.15, 1.25, wide) * (1.0 - fin);
          if (style >= 4u) {
            // Glass towers: dark louvered penthouse screen at top.
            let louver = band(fract(y / 0.18) * 0.18, 0.09, 0.04, wide) * close;
            albedo = mix(albedo * 0.85, vec3f(0.085, 0.095, 0.105) * (0.75 + 0.45 * louver), vent_band);
            glass = vent_band * 0.15;
          } else {
            // Stone/concrete towers: taller crown windows with vertical pilasters.
            let pane = band(y + inset.y, in.wall.y - 2.15, 1.15, wide) * (1.0 - fin);
            glass = min(vent_band, pane);
            albedo *= 1.0 - 0.55 * (vent_band - glass);
          }
        } else {
          // Middle floors: deep punched reveals or curtain walls with multi-layer office interior depth & fins <= 4.8 m.
          switch (style) {
            // Punched windows, in ones and in pairs, with structural vertical fins.
            case 0u, 1u, 2u: {
              let pitch = select(3.0, select(2.3, 4.6, style == 2u), style != 0u);
              let half_w = select(0.95, select(0.55, 1.55, style == 2u), style != 0u);
              let half_h = select(0.98, select(1.08, 0.84, style == 2u), style != 0u);
              let center = select(1.82, 1.72, style == 2u);
              let x = fract(u / pitch) * pitch - pitch * 0.5;
              let opening = band(up, center, half_h, wide) * band(x, 0.0, half_w, wide);
              let pane = band(pane_up, center, half_h, wide) * band(x + inset.x, 0.0, half_w, wide);
              let pier = select(0.0, band(x, 0.0, 0.16, wide), style == 2u);
              glass = min(opening, pane) * (1.0 - pier);
              albedo *= 1.0 - 0.68 * (opening - glass) * top;
              let sill = band(up, center - half_h - 0.08, 0.08, wide) * band(x, 0.0, half_w + 0.12, wide);
              let fin_sh = band(abs(x), pitch * 0.5 - 0.08, 0.08, wide) * close;
              albedo *= (1.0 + 0.35 * sill * top * close) * (1.0 - 0.22 * fin_sh);
              // Subtle vertical pilaster relief so walls never read flat.
              let spandrel = band(up, 0.14, 0.14, wide) * close;
              albedo *= 1.0 - 0.14 * spandrel;
            }
            // Ribbons from corner to corner, with vertical curtain-wall mullions & stone/panel joints <= 3.3 m.
            case 3u: {
              let mullion = band(fract(u / 1.65) * 1.65, 0.0, 0.075, wide) * smoothstep(1.2, 0.25, wide);
              let opening = band(up, 1.85, 0.94, wide);
              let pane = band(pane_up, 1.85, 0.94, wide);
              glass = min(opening, pane) * (1.0 - 0.85 * mullion);
              albedo *= 1.0 - 0.52 * (opening - glass);
              let seam = band(fract(u / 3.3) * 3.3, 0.0, 0.05, wide) * smoothstep(0.6, 0.1, wide);
              albedo *= 1.0 - 0.22 * seam;
            }
            case 6u: {
              // Banded glass tower with pilasters every 4.5 m (never > 6 m blank).
              let mullion = band(fract(u / 1.5) * 1.5, 0.0, 0.075, wide) * smoothstep(1.2, 0.25, wide);
              let pilaster = band(fract(u / 4.5) * 4.5, 2.25, 0.42, wide);
              glass = band(up, 1.9, 1.25, wide) * (1.0 - pilaster) * (1.0 - 0.80 * mullion);
              albedo *= 1.0 - 0.18 * band(fract(u / 4.5) * 4.5, 1.82, 0.05, wide) * close;
            }
            // Full glass curtain wall with crisp structural mullions, spandrel bands & visible office ceilings/columns inside.
            default: {
              let bar_h = band(up, 0.18, 0.22, wide);
              let bar_v = band(fract(u / 1.5) * 1.5, 0.75, 0.055, wide);
              let col_v = band(fract(u / 4.5) * 4.5, 0.0, 0.12, wide);
              glass = 1.0 - 0.82 * max(bar_h, max(bar_v, col_v));
            }
          }
          // Office interior depth behind tower glass: recessed ceiling slab, vertical columns, and half-drawn blinds.
          if (glass > 0.01 && wide < 0.75) {
            let o_det = 1.0 - smoothstep(0.22, 0.75, wide);
            let o_room = vec2i(floor(vec2f(u / 3.0, y / floors))) + i32(in.wall.w * 9000.0);
            let o_blind = chance(mixed(o_room, 738u));
            let o_back = vec2f(u, up) + ray * 1.45;
            let o_ceil = smoothstep(2.65, 3.05, o_back.y);
            let o_col = band(fract(o_back.x / 4.5) * 4.5, 2.25, 0.26, wide);
            let o_shade = smoothstep(2.9 - 1.5 * o_blind - wide, 2.9 - 1.5 * o_blind + wide, pane_up) * step(0.45, o_blind);
            let o_color = mix(vec3f(0.16, 0.17, 0.18) * (1.0 - 0.45 * o_col), vec3f(0.38, 0.36, 0.32), o_shade);
            furnishing = mix(o_color, vec3f(0.48, 0.46, 0.40), o_ceil * 0.65) * o_det;
          }
        }
        glass *= top;
      } else {
        // Commercial & civic block: 4 distinct relief materials, weathering, salt line, services, recessed shopfronts & upper rooms.
        let wall_n = n;
        let mat = in.extra >> 4u;
        let shop_id = in.extra & 15u;
        let boarded = in.build == SHOP_BOARDED;
        let tangent = vec3f(n.z, 0.0, -n.x);
        var stain = vec2f(0.5);
        if (street && SHOP) {
          // Single strokes sample per near commercial wall pixel, reused for brick patina, runoff, plinth splash & plywood grain.
          if (close > 0.01) {
            stain = textureSampleLevel(strokes, repeats, vec2f(u / 6.5, y / 26.0) + front.own, log2(max(wide * 37.0, 1.0))).rg;
            albedo *= 0.86 + 0.28 * stain.r;
          }
          let near_m = smoothstep(0.08, 0.015, wide);
          if (mat == 0u) {
            // 0: Running-bond brick with mortar groove normal relief, per-brick colour variation & pale stone floor band.
            let row = floor(y / 0.082);
            let brick = vec2f(u / 0.25 + 0.5 * (row - 2.0 * floor(row * 0.5)), y / 0.082);
            let fx = fract(brick.x);
            let fy = fract(brick.y);
            let joint = 1.0 - band(fx, 0.5, 0.45, wide / 0.25) * band(fy, 0.5, 0.41, wide / 0.082);
            let tone = chance(mixed(vec2i(floor(brick)), 742u));
            albedo *= 1.0 + near_m * ((tone - 0.5) * 0.36 - 0.28 * joint);
            if (RICH && near_m > 0.01) {
              n = normalize(n + vec3f(0.0, (fy - 0.5) * 0.22 * near_m, 0.0) + tangent * (fx - 0.5) * 0.10 * near_m);
            }
            albedo *= 0.90 + 0.20 * stain.g;
            albedo = mix(albedo, vec3f(0.44, 0.41, 0.35), 0.78 * band(up, 0.10, 0.13, wide) * step(3.6, y));
          } else if (mat == 1u) {
            // 1: Alaskan horizontal lap siding or vertical board-and-batten with shadow + catchlight normal tilt.
            let vertical = front.own.x > 0.62;
            if (vertical) {
              let batten = band(fract(u / 0.28) * 0.28, 0.0, 0.032, wide);
              let plank_t = chance(mixed(vec2i(i32(floor(u / 0.28)), i32(in.wall.w * 900.0)), 744u));
              albedo *= 1.0 + close * ((plank_t - 0.5) * 0.14 - 0.24 * batten);
              if (RICH && near_m > 0.01) {
                n = normalize(n + tangent * (fract(u / 0.28) - 0.5) * 0.26 * near_m);
              }
            } else {
              let lap = fract(y / 0.20) * 0.20;
              let lap_sh = band(lap, 0.022, 0.028, wide);
              let lap_hi = band(lap, 0.175, 0.025, wide);
              let board_t = chance(mixed(vec2i(i32(floor(y / 0.20)), i32(in.wall.w * 900.0)), 745u));
              albedo *= 1.0 + close * ((board_t - 0.5) * 0.12 - 0.28 * lap_sh + 0.09 * lap_hi);
              if (RICH && near_m > 0.01) {
                n = normalize(n + vec3f(0.0, -0.20 * near_m * (1.0 - lap / 0.20), 0.0));
              }
            }
            // Crisp corner trim boards on timber siding.
            let corner_b = max(band(u, 0.0, 0.16, wide), band(u, in.wall.x, 0.16, wide));
            albedo = mix(albedo, vec3f(0.62, 0.60, 0.54), corner_b * close);
          } else if (mat == 2u) {
            // 2: Corrugated steel cladding: crisp vertical ribs with normal catchlight & horizontal sheet laps.
            let rib_p = fract(u / 0.24);
            let rib_sh = band(rib_p * 0.24, 0.06, 0.045, wide);
            let rib_hi = band(rib_p * 0.24, 0.18, 0.040, wide);
            let lap_h = band(fract(y / 3.0) * 3.0, 0.0, 0.03, wide);
            albedo *= (1.0 - 0.24 * rib_sh * close + 0.12 * rib_hi * close) * (1.0 - 0.18 * lap_h * close);
            if (close > 0.01) {
              n = normalize(n + tangent * sin(rib_p * 6.283185) * 0.34 * close);
            }
          } else {
            // 3: Rendered concrete block / CMU / scored stucco with horizontal/vertical joints and grit.
            let row = floor(y / 0.21);
            let cmu = vec2f(u / 0.42 + 0.5 * (row - 2.0 * floor(row * 0.5)), y / 0.21);
            let c_joint = 1.0 - band(fract(cmu.x), 0.5, 0.46, wide / 0.42) * band(fract(cmu.y), 0.5, 0.44, wide / 0.21);
            let c_tone = chance(mixed(vec2i(floor(cmu)), 746u));
            let exp_j = max(band(up, 0.06, 0.03, wide), band(fract(u / 4.4) * 4.4, 0.0, 0.03, wide));
            albedo *= (1.0 - 0.26 * exp_j * close) * (1.0 + near_m * ((c_tone - 0.5) * 0.14 - 0.18 * c_joint));
          }
          // Vertical corner pilasters so every building edge reads crisp and architectural.
          let end_pier = max(band(u, 0.0, 0.34, wide), band(u, in.wall.x, 0.34, wide));
          albedo = mix(albedo, albedo * 0.80 + vec3f(0.035), end_pier * step(3.5, y) * close);
          // Runoff weather streaks down from parapet coping.
          let top_streak = (1.0 - smoothstep(0.15, 1.85, in.wall.y - y)) * smoothstep(0.42, 0.82, stain.g);
          albedo *= 1.0 - 0.24 * top_streak * close;
        } else {
          let panel_v = band(fract(u / 3.4) * 3.4, 0.0, 0.04, wide) * close;
          let panel_h = band(fract(y / 1.1) * 1.1, 0.0, 0.03, wide) * close;
          albedo *= 1.0 - 0.12 * panel_v - 0.07 * panel_h;
        }

        // Base course (concrete/stone plinth) + winter slush splash & chalky road-salt line along the foot (reusing `stain`, 0 extra texture reads).
        if (y < 0.78) {
          let plinth_h = 0.48;
          let plinth_cap = band(y, plinth_h, 0.045, wide) * close;
          let in_plinth = 1.0 - smoothstep(plinth_h - wide, plinth_h + wide, y);
          let plinth_j = band(fract(u / 1.2) * 1.2, 0.0, 0.02, wide) * close;
          let plinth_c = vec3f(0.245, 0.240, 0.228) * (1.0 - 0.24 * plinth_j);
          albedo = mix(albedo, plinth_c, in_plinth);
          albedo = mix(albedo, vec3f(0.38, 0.37, 0.35), plinth_cap);
          if (SHOP && close > 0.01) {
            let ripple = 0.5 + 0.5 * sin(u * 1.7 + front.own.x * 6.283);
            let sp = mix(stain, vec2f(ripple, 1.0 - ripple), 0.35);
            let splash = (1.0 - smoothstep(0.08, 0.42 + 0.22 * sp.y, y)) * (0.45 + 0.55 * sp.x);
            albedo *= 1.0 - 0.34 * splash * close;
            if (land.look.w > 0.05) {
              let salt_band = band(y, 0.28 + 0.10 * (sp.x - 0.5), 0.11, wide) * smoothstep(0.42, 0.78, sp.y) * land.look.w * close;
              albedo = mix(albedo, vec3f(0.62, 0.63, 0.64), salt_band * 0.48);
            }
          }
        }

        // Tall downtown office/civic block (>15.5 m): distinct lit ground-floor lobby + distinct top crown floor + fins <= 4.8 m.
        let tall_block = !PACIFIC && in.wall.y > 15.5;
        let street_front = !PACIFIC && in.wall.y <= 15.5 && (face_side < 1.5 || (face_side > 2.5 && in.wall.x >= 9.0));
        if (tall_block && y < 4.4) {
          // Downtown block ground-floor lobby colonnade with recessed architectural piers, interior columns & warm light.
          let bay_w = 4.2;
          let bx = fract(u / bay_w) * bay_w;
          let opening = band(bx, bay_w * 0.5, bay_w * 0.5 - 0.52, wide) * band(y, 2.15, 1.85, wide);
          let lob_in = ray * 0.28;
          let pane = band(bx + lob_in.x, bay_w * 0.5, bay_w * 0.5 - 0.52, wide) * band(y + lob_in.y, 2.15, 1.85, wide);
          let bar = max(band(y, 3.05, 0.055, wide), band(bx, bay_w * 0.5, 0.05, wide)) * close;
          albedo = mix(albedo * 0.76 + vec3f(0.04), vec3f(0.18, 0.18, 0.17), step(y, 0.48));
          glass = min(opening, pane) * (1.0 - bar);
          albedo *= 1.0 - 0.62 * (opening - glass);
          let l_back = vec2f(bx, y) + ray * 1.85;
          let l_col = band(fract(l_back.x / 3.8) * 3.8, 1.9, 0.28, wide);
          let l_desk = band(l_back.x, bay_w * 0.5, 1.15, wide) * step(l_back.y, 1.12);
          let l_wall_panel = band(fract(l_back.x / 1.1) * 1.1, 0.0, 0.04, wide) * step(1.12, l_back.y) * step(l_back.y, 3.05);
          let l_ceil = smoothstep(3.05, 3.65, l_back.y);
          let l_strip = band(l_back.y, 3.42, 0.085, wide) * band(l_back.x, bay_w * 0.5, 1.25, wide);
          let l_pendant = (1.0 - smoothstep(0.10, 0.16 + wide, length(vec2f(fract(l_back.x / 2.1) * 2.1 - 1.05, l_back.y - 2.65))));
          var lob_c = mix(vec3f(0.17, 0.145, 0.115) * (1.0 - 0.28 * l_wall_panel), vec3f(0.065, 0.055, 0.048), max(l_col * 0.78, l_desk * 0.90));
          lob_c = mix(lob_c, vec3f(0.32, 0.28, 0.22), l_ceil * 0.65);
          furnishing = lob_c;
          warm_glow = (0.10 + 0.30 * dusk) * (0.32 + 0.50 * l_ceil + 1.10 * max(l_strip, l_pendant)) * (1.0 - 0.65 * max(l_col, l_desk));
          lamplight = max(lamplight, (0.10 + 0.42 * dusk) * smoothstep(4.4, 2.8, y) * (1.0 - opening));
        } else if (y < 3.55 && in.wall.x > 5.0 && in.wall.y >= 3.5 && (street_front || PACIFIC)) {
          if (!SHOP) {
            // Lean mid-distance shopfront (> 180 m): framed dark glass bays + flat warm interior gradient (0 texture reads, no shop_interior/glyphs).
            let run = in.wall.x;
            let count = max(1.0, floor(run / 3.4 + 0.5));
            let shop_bay = fract(u / (run / count)) * 3.6;
            if (boarded) {
              let cov = band(y, 1.62, 1.02, wide) * band(shop_bay, 1.8, 1.36, wide);
              albedo = mix(albedo, vec3f(0.32, 0.24, 0.15), cov);
            } else {
              let win_m = band(y, 1.66, 1.02, wide) * band(shop_bay, 1.8, 1.34, wide);
              glass = win_m;
              let flat = shop_flat_room(y, shop_id, dusk);
              furnishing = flat.color;
              warm_glow = flat.glow;
            }
          } else {
          // Ground-floor shopfront: 15 cm recessed framed windows with sills, multi-layer parallax interior, recessed door,
          // wall sconces, awning cast shadow, and boarded-up treatment for empty bays.
          let run = in.wall.x;
          let count = max(1.0, floor(run / 3.4 + 0.5));
          let pitch = run / count;
          let cell = floor(u / pitch);
          let shop_bay = fract(u / pitch) * 3.6;
          let entry = cell == floor(count * 0.5);
          let seed_y = i32(in.wall.w * 9000.0) + i32(shop_id) * 97;
          let accent = shop_accent(shop_id);

          // Cast awning shadow + soft overhang AO down onto the storefront below y = 2.82 m.
          if (!boarded && face_side < 1.5) {
            let sun_n = max(dot(n, frame.sun.xyz), 0.14);
            let drop = 0.28 + 1.15 * max(frame.sun.y, 0.0) / sun_n;
            let below_aw = 2.82 - y;
            if (below_aw > 0.0) {
              direct *= mix(1.0, smoothstep(drop - 0.18 - wide, drop + 0.18 + wide, below_aw), close);
              ambient *= mix(1.0, 0.54 + 0.46 * smoothstep(0.0, 1.35, below_aw), close);
            }
          }

          if (boarded) {
            // Empty shop with weathered plywood/OSB sheets nailed over window and door openings + dark framing battens (reusing `stain`, 0 extra reads).
            let win_outer = band(y, 1.62, 1.08, wide) * band(shop_bay, 1.8, 1.44, wide);
            let win_inner = band(y, 1.62, 0.98, wide) * band(shop_bay, 1.8, 1.34, wide);
            let door_o = select(0.0, band(shop_bay, 1.8, 0.58, wide) * band(y, 1.15, 1.15, wide), entry);
            let covered = max(win_inner, door_o);
            let ply = vec3f(0.36, 0.27, 0.16) * (0.76 + 0.38 * stain.r) * (0.90 + 0.16 * stain.g);
            let sheet_seam = max(band(fract(shop_bay / 1.2) * 1.2, 0.0, 0.025, wide), band(fract(y / 1.2) * 1.2, 0.0, 0.025, wide));
            let batten = max(band(y, 1.62, 0.055, wide), band(shop_bay, 1.8, 0.055, wide));
            albedo = mix(albedo, vec3f(0.09, 0.09, 0.095), win_outer * (1.0 - win_inner));
            albedo = mix(albedo, ply * (1.0 - 0.38 * sheet_seam) * (1.0 - 0.16 * batten), covered);
            // Faded ghost rectangle where the old fascia sign used to be.
            let ghost = band(y, 3.22, 0.30, wide) * band(u, run * 0.5, min(run * 0.34, 3.2), wide);
            albedo *= 1.0 - 0.16 * ghost * close;
          } else {
            // Active shopfront: tiled/panelled bulkhead kickplate, proud sill with snow & drip stains, 15 cm recessed windows,
            // and a deeper 55 cm recessed door vestibule with handle, doormat & lit entry.
            let frame_c = select(vec3f(0.075, 0.082, 0.090), mix(accent * 0.65, vec3f(0.18, 0.14, 0.10), 0.4), (shop_id & 1u) == 0u);
            let kick = band(y, 0.30, 0.26, wide) * band(shop_bay, 1.8, 1.46, wide) * select(1.0, 0.0, entry);
            let kick_c = mix(accent * 0.72, vec3f(0.18, 0.17, 0.16), 0.45);
            let kick_tile = band(fract(shop_bay / 0.32) * 0.32, 0.0, 0.015, wide) * close;
            albedo = mix(albedo, kick_c * (1.0 - 0.22 * kick_tile), kick);

            if (entry) {
              // Recessed door vestibule (55 cm deep) with dark glass returns, kickplate, metal push-bar handle, doormat & warm entry light.
              let v_outer = band(shop_bay, 1.8, 1.38, wide) * band(y, 1.40, 1.38, wide);
              let v_inner = band(shop_bay, 1.8, 1.26, wide) * band(y, 1.38, 1.30, wide);
              let v_ray = ray * 0.55;
              let d_at = vec2f(shop_bay, y) + v_ray;
              let door_frame = band(d_at.x, 1.8, 0.58, wide) * band(d_at.y, 1.18, 1.14, wide);
              let door_leaf = band(d_at.x, 1.8, 0.50, wide) * band(d_at.y, 1.16, 1.08, wide);
              let door_glass = band(d_at.x, 1.8, 0.38, wide) * band(d_at.y, 1.46, 0.64, wide);
              let transom = band(d_at.x, 1.8, 0.54, wide) * band(d_at.y, 2.50, 0.18, wide);
              let sidelight = band(abs(d_at.x - 1.8), 0.88, 0.28, wide) * band(d_at.y, 1.50, 0.96, wide);
              // Vestibule dark soffit, side walls & recessed threshold floor.
              let in_vest = v_inner;
              albedo = mix(albedo, frame_c, v_outer * (1.0 - v_inner));
              albedo = mix(albedo, vec3f(0.065, 0.062, 0.058), in_vest);
              // Warm lit entry doorway & side returns inside the alcove.
              let side_wall = in_vest * (1.0 - door_frame) * (1.0 - sidelight);
              albedo = mix(albedo, albedo * 0.65 + vec3f(0.05, 0.045, 0.04), side_wall);
              // Door leaf, bottom aluminium kickplate, bright metallic push-bar / vertical handle.
              let door_c = mix(accent * 0.85, vec3f(0.14, 0.09, 0.055), 0.35);
              albedo = mix(albedo, frame_c * 1.15, door_frame * in_vest);
              albedo = mix(albedo, door_c, door_leaf * in_vest);
              let kick_plate = band(d_at.x, 1.8, 0.46, wide) * band(d_at.y, 0.18, 0.12, wide) * door_leaf;
              let push_bar = band(d_at.x, 1.8, 0.36, wide) * band(d_at.y, 1.02, 0.032, wide) * door_leaf;
              let handle_v = band(d_at.x, 2.16, 0.028, wide) * band(d_at.y, 1.06, 0.16, wide) * door_leaf;
              albedo = mix(albedo, vec3f(0.56, 0.58, 0.60), max(kick_plate * 0.65, max(push_bar, handle_v)) * in_vest * close);
              // Dark coir/rubber doormat lying across the threshold foot.
              let mat_m = band(shop_bay, 1.8, 0.68, wide) * band(y, 0.06, 0.06, wide);
              albedo = mix(albedo, vec3f(0.042, 0.038, 0.035), mat_m * close);
              // Glass on door, transom & sidelights with warm shop vestibule light behind it (only near glass pixels run shop_interior).
              glass = in_vest * clamp(door_glass + transom + sidelight, 0.0, 1.0) * (1.0 - max(push_bar, handle_v));
              if (glass > 0.01) {
                let flat = shop_flat_room(y, shop_id, dusk);
                if (wide < 0.18) {
                  let inside = shop_interior(shop_bay, y, ray, shop_id, i32(cell), seed_y, true, wide, dusk);
                  let blend = smoothstep(0.10, 0.18, wide);
                  furnishing = mix(inside.color, flat.color, blend);
                  warm_glow = max(mix(inside.glow, flat.glow, blend), (0.14 + 0.40 * dusk) * in_vest);
                } else {
                  furnishing = flat.color;
                  warm_glow = max(flat.glow, (0.14 + 0.36 * dusk) * in_vest);
                }
              } else {
                warm_glow = (0.12 + 0.32 * dusk) * in_vest;
              }
              // Overhead vestibule ceiling downlight washing the door & threshold at dusk/night.
              let entry_pool = exp(-dot((vec2f(shop_bay - 1.8, y - 1.85)) / vec2f(1.25, 1.55), vec2f(shop_bay - 1.8, y - 1.85) / vec2f(1.25, 1.55)));
              lamplight = max(lamplight, (0.18 + 0.85 * dusk) * entry_pool * v_outer);
              // Glistening icicles hanging along the doorway header in winter.
              if (land.look.w > 0.05) {
                let ic = icicles(u, 2.78 - y, wide, seed_y + 13);
                albedo = mix(albedo, vec3f(0.78, 0.88, 0.98), ic * 0.90);
                glass = max(glass, ic * 0.65);
              }
            } else {
              // 15 cm recessed display window in real frame with proud sill, snow pillow, drip stains & multi-layer parallax interior.
              let win_outer = band(y, 1.66, 1.12, wide) * band(shop_bay, 1.8, 1.44, wide);
              let win_inner = band(y, 1.66, 1.02, wide) * band(shop_bay, 1.8, 1.34, wide);
              let w_inset = ray * 0.15;
              let pane_in = band(y + w_inset.y, 1.66, 1.02, wide) * band(shop_bay + w_inset.x, 1.8, 1.34, wide);
              let transom_bar = band(y, 2.28, 0.048, wide) * close;
              let mid_mullion = band(shop_bay, 1.8, 0.042, wide) * close;
              let frame_bars = max(transom_bar, mid_mullion);
              // Outer frame & dark 15 cm deep jamb/soffit reveal.
              albedo = mix(albedo, frame_c, win_outer * (1.0 - win_inner));
              let reveal_band = win_inner * (1.0 - pane_in);
              albedo = mix(albedo, frame_c * 0.45, reveal_band);
              glass = min(win_inner, pane_in) * (1.0 - frame_bars);
              albedo = mix(albedo, frame_c * 0.92, win_inner * frame_bars);
              // Proud projecting sill at y = 0.56 m with winter snow & dark runoff streaks under corners.
              let sill_m = band(y, 0.56, 0.06, wide) * band(shop_bay, 1.8, 1.50, wide);
              albedo = mix(albedo, vec3f(0.46, 0.44, 0.40), sill_m * close);
              if (land.look.w > 0.05) {
                let sill_snow = band(y, 0.63, 0.045, wide) * band(shop_bay, 1.8, 1.44, wide) * land.look.w * close;
                albedo = mix(albedo, SNOW * 0.92, sill_snow);
                glass *= 1.0 - sill_snow;
              }
              // Dark runoff stains descending from both sill corners.
              let drip_x = min(abs(shop_bay - 0.34), abs(shop_bay - 3.26));
              let drip = band(drip_x, 0.0, 0.14, wide) * smoothstep(0.05, 0.54, y) * (1.0 - smoothstep(0.54, 0.58, y));
              albedo *= 1.0 - 0.28 * drip * close;
              // Multi-layer parallax interior behind glass: strictly near glass pixels only (never on brick or at 150 m).
              if (glass > 0.01) {
                let flat = shop_flat_room(y, shop_id, dusk);
                if (wide < 0.18) {
                  let inside = shop_interior(shop_bay, y, ray, shop_id, i32(cell), seed_y, false, wide, dusk);
                  let blend = smoothstep(0.10, 0.18, wide);
                  furnishing = mix(inside.color, flat.color, blend);
                  warm_glow = mix(inside.glow, flat.glow, blend);
                } else {
                  furnishing = flat.color;
                  warm_glow = flat.glow;
                }
              }
            }

            // Wall sconce lamps mounted on the piers beside the door & between shop bays.
            let pier_x = min(shop_bay, 3.6 - shop_bay);
            let sconce_housing = band(pier_x, 0.08, 0.07, wide) * band(y, 2.38, 0.11, wide);
            let sconce_bulb = band(pier_x, 0.08, 0.045, wide) * band(y, 2.32, 0.055, wide);
            albedo = mix(albedo, vec3f(0.05, 0.05, 0.055), sconce_housing * close);
            albedo = mix(albedo, vec3f(0.96, 0.80, 0.48), sconce_bulb * close);
            let lamp_d = vec2f(pier_x - 0.08, (y - 2.10) * 0.72);
            lamplight = max(lamplight, (0.06 + 0.65 * dusk) * exp(-dot(lamp_d, lamp_d) * 1.15) + (0.25 + 2.2 * dusk) * sconce_bulb * close);
          }
          }
        } else if (y < 3.55 && !PACIFIC && !tall_block) {
          // Side / rear wall of a commercial shop: NEVER blank > 6 m!
          // Structural pilasters every <= 4.6 m, service steel door with overhead utility lamp, louvered vents & electric meter.
          let bays = max(1.0, floor(in.wall.x / 4.4 + 0.5));
          let pitch = in.wall.x / bays;
          let bx = fract(u / pitch) * pitch;
          let cell = floor(u / pitch);
          let pilaster = band(min(bx, pitch - bx), 0.0, 0.22, wide);
          albedo = mix(albedo, albedo * 0.78 + vec3f(0.03), pilaster * close);
          albedo *= 1.0 - 0.30 * band(min(bx, pitch - bx), 0.26, 0.04, wide) * close;
          // Recessed steel service door in one bay.
          if (cell == floor(bays * 0.5) && pitch >= 2.8) {
            let df = band(bx, pitch * 0.5, 0.58, wide) * band(y, 1.12, 1.12, wide);
            let dl = band(bx, pitch * 0.5, 0.48, wide) * band(y, 1.08, 1.06, wide);
            let handle = band(bx, pitch * 0.5 + 0.34, 0.045, wide) * band(y, 1.02, 0.07, wide);
            let lamp = band(bx, pitch * 0.5, 0.16, wide) * band(y, 2.48, 0.07, wide);
            albedo = mix(albedo, vec3f(0.18, 0.18, 0.185), df);
            albedo = mix(albedo, vec3f(0.28, 0.29, 0.30), dl);
            albedo = mix(albedo, vec3f(0.55), handle * close);
            albedo = mix(albedo, vec3f(0.95, 0.84, 0.55), lamp * close);
            let reach = vec2f(bx - pitch * 0.5, y - 2.05) / vec2f(1.3, 1.5);
            lamplight = max(lamplight, (0.05 + 0.55 * dusk) * exp(-dot(reach, reach)) + (0.2 + 1.8 * dusk) * lamp * close);
          } else {
            // High clerestory window or louvered mechanical wall vent.
            let vh = mixed(vec2i(i32(cell), i32(in.wall.w * 9000.0)), 768u);
            if (chance(vh) < 0.55 && in.wall.y >= 3.8) {
              let cw_f = band(bx, pitch * 0.5, min(pitch * 0.32, 0.95), wide) * band(y, 2.45, 0.42, wide);
              let cw_p = band(bx, pitch * 0.5, min(pitch * 0.32, 0.95) - 0.07, wide) * band(y, 2.45, 0.35, wide);
              albedo = mix(albedo, vec3f(0.14, 0.145, 0.15), cw_f * (1.0 - cw_p));
              glass = max(glass, cw_p);
            } else {
              let vent = band(bx, pitch * 0.5, 0.38, wide) * band(y, 2.15, 0.28, wide);
              let slats = band(fract(y / 0.075) * 0.075, 0.038, 0.018, wide);
              albedo = mix(albedo, vec3f(0.20, 0.21, 0.22) * (0.65 + 0.65 * slats), vent * close);
              let v_stain = band(bx, pitch * 0.5, 0.36, wide) * smoothstep(1.25, 1.87, y) * (1.0 - smoothstep(1.87, 1.92, y));
              albedo *= 1.0 - 0.22 * v_stain * close;
            }
          }
          // Galvanized electricity meter box + vertical conduit pipe near the first corner.
          let m_u = 1.15;
          if (in.wall.x >= 3.2) {
            let conduit = band(u, m_u, 0.025, wide) * step(0.45, y) * step(y, min(in.wall.y - 0.4, 3.35));
            let m_box = band(u, m_u, 0.17, wide) * band(y, 1.48, 0.24, wide);
            let m_dial = 1.0 - smoothstep(0.06, 0.085 + wide, length(vec2f(u - m_u, y - 1.54)));
            albedo = mix(albedo, vec3f(0.42, 0.44, 0.46), max(conduit, m_box) * close);
            albedo = mix(albedo, vec3f(0.08, 0.10, 0.11), m_dial * close);
          }
        } else {
          // Break any long unsplit face (e.g. wide side walls >= 16 m) every 9..14 m into distinct material & roofline bays.
          var seg_win = front.windows;
          var painted_bay = false;
          let stair_tower = tall_block && in.wall.x <= 6.2;
          if (!PACIFIC && in.wall.x >= 16.0) {
            let seg_n = max(2.0, floor(in.wall.x / 11.5 + 0.5));
            let seg_w = in.wall.x / seg_n;
            let seg_k = floor(u / seg_w);
            let seg_u = fract(u / seg_w) * seg_w;
            let seg_h = mixed(vec2i(i32(seg_k), i32(in.wall.w * 9000.0) + i32(face_side * 31.0)), 749u);
            let seg_mat = (mat + u32(seg_k)) & 3u;
            albedo = shop_wall_base(seg_mat, hash_f(seg_h, 0u), hash_f(seg_h, 8u));
            seg_win = min(u32(hash_f(seg_h, 16u) * 3.0), 2u);
            // Crisp vertical reveal seam & stepped painted parapet band per 11.5 m bay.
            let seam = band(min(seg_u, seg_w - seg_u), 0.0, 0.14, wide);
            albedo *= 1.0 - 0.34 * seam * close;
            let band_drop = 0.55 + 0.75 * floor(hash_f(seg_h, 24u) * 3.0);
            let cap_band = band(in.wall.y - y, band_drop, 0.18, wide);
            albedo = mix(albedo, vec3f(0.46, 0.44, 0.40), cap_band * close);
            // Occasional painted blind masonry bay (~14% on long secondary/side walls >= 24 m), never erasing main front windows.
            let seg_h2 = mixed(vec2i(i32(seg_k), i32(in.wall.w * 9000.0) + 13), 753u);
            painted_bay = face_side > 1.5 && in.wall.x >= 24.0 && hash_f(seg_h2, 0u) < 0.15 && seg_u > 0.6 && seg_u < seg_w - 0.6;
          }
          // Upper floors of commercial & downtown blocks: varied framed windows with 15 cm reveals, snow sills,
          // curtains & half-drawn blinds lit toward evening, stair towers, painted walls, fire escapes & window ACs.
          var pitch = select(3.4, 2.7 + 1.4 * in.wall.w, PACIFIC);
          var size = vec3f(1.20, 0.84, 1.75);
          var casing = vec3f(0.56, 0.55, 0.52);
          if (street) {
            let bays = max(1.0, floor(in.wall.x / select(select(3.4, 2.4, seg_win == 1u), 4.2, seg_win == 2u) + 0.5));
            pitch = in.wall.x / bays;
            if (seg_win == 1u) { size = vec3f(0.64 * 3.4 / pitch, 1.08, 1.90); }
            if (seg_win == 2u) { size = vec3f(1.40, 0.80, 1.80); }
            casing = select(vec3f(0.56, 0.55, 0.52), vec3f(0.075, 0.08, 0.085), front.own.y > 0.50 && mat != 0u);
          }
          let bay = fract(u / pitch) * 3.4;
          let frame_box = band(up, size.z, size.y + 0.10, wide) * band(bay, 1.7, size.x + 0.10, wide) * top;
          let pane = band(up, size.z, size.y, wide) * band(bay, 1.7, size.x, wide) * top;
          var mullion = band(bay, 1.7, 0.04, wide) * close;
          if (street && seg_win == 1u) { mullion = band(up, size.z + 0.1, 0.045, wide) * close; }
          if (street && seg_win == 2u) { mullion = band(abs(bay - 1.7), 0.5, 0.04, wide) * close; }
          if (stair_tower) {
            // Dedicated vertical stair tower: continuous glazed stairwell slot with half-landing slabs.
            let slot_w = min(in.wall.x * 0.28, 1.05);
            let slot_f = band(u, in.wall.x * 0.5, slot_w + 0.14, wide) * step(3.6, y) * step(y, in.wall.y - 1.1);
            let slot_p = band(u, in.wall.x * 0.5, slot_w, wide) * step(3.6, y) * step(y, in.wall.y - 1.1);
            let landing = band(fract((y + 1.7) / 3.4) * 3.4, 0.0, 0.24, wide);
            albedo = mix(albedo, vec3f(0.16, 0.17, 0.18), slot_f * (1.0 - slot_p) * close);
            albedo = mix(albedo, vec3f(0.24, 0.24, 0.23), slot_p * landing);
            glass = slot_p * (1.0 - landing);
            furnishing = vec3f(0.18, 0.16, 0.13) * (1.0 - 0.5 * (1.0 - evening()));
            lamp = vec3f(1.22, 0.96, 0.62);
            warm_glow = evening() * 0.52 * glass;
          } else if (painted_bay) {
            // Painted blind masonry wall with framed heritage colour field breaking up window rows.
            let panel = band(y, in.wall.y * 0.58, in.wall.y * 0.28, wide);
            let border_p = panel * (1.0 - band(y, in.wall.y * 0.58, in.wall.y * 0.24, wide));
            let stripe_p = band(y, in.wall.y * 0.58, 0.35, wide);
            let paint_c = shop_accent(u32(floor(u / 11.5)) + shop_id) * 0.85 + vec3f(0.06);
            albedo = mix(albedo, paint_c, panel * 0.82);
            albedo = mix(albedo, vec3f(0.76, 0.72, 0.62), max(border_p, stripe_p * 0.55) * close);
          } else {
          if (street && seg_win == 1u) {
            let stone = band(up, size.z + size.y + 0.20, 0.13, wide) * band(bay, 1.7, size.x + 0.20, wide) * top;
            albedo = mix(albedo, vec3f(0.42, 0.39, 0.33), stone * close);
          }
          if (street && seg_win == 2u && mat != 0u) {
            let under = band(up, size.z - size.y - 0.42, 0.26, wide) * band(bay, 1.7, size.x + 0.10, wide) * top;
            albedo = mix(albedo, albedo * vec3f(0.46, 0.52, 0.58), under * smoothstep(1.4, 0.4, wide));
          }
          // Vertical structural pilasters between bays on tall blocks so no wall > 6 m is featureless.
          if (tall_block) {
            let fin = band(min(bay, 3.4 - bay), 0.0, 0.18, wide);
            albedo = mix(albedo, albedo * 0.80 + vec3f(0.03), fin * close);
          }
          albedo = mix(albedo, casing, frame_box * (1.0 - pane) * close);
          let inset_pane = band(pane_up, size.z, size.y, wide) * band(bay + inset.x, 1.7, size.x, wide);
          glass = min(pane, inset_pane) * (1.0 - 0.85 * mullion);
          albedo *= 1.0 - 0.66 * (pane - glass);
          // Upstairs rooms: each window gets its own lamp (most dark, warmer/cooler/brighter/dimmer, occasional blue TV),
          // cheap 1-plane back wall + ceiling lamp, half-down blind/curtains, and occasional windowsill plant.
          let room = vec2i(floor(vec2f(u / pitch, y / floors))) + i32(in.wall.w * 9000.0) + i32(n.x * 17.0);
          let rh = mixed(room, 736u);
          let r_lit = hash_f(rh, 0u);
          let r_lamp = hash_f(rh, 8u);
          let r_bright = 0.34 + 0.96 * hash_f(rh, 16u);
          let blind = chance(mixed(room, 735u));
          let cur_kind = chance(mixed(room, 737u));
          let detail = 1.0 - smoothstep(0.28, 0.95, wide);
          let lit_ev = (1.0 - smoothstep(0.04, 0.22, frame.sun.y)) * step(0.68, r_lit) * r_bright;
          let is_tv = r_lamp >= 0.85;
          if (r_lamp < 0.34) {
            lamp = vec3f(1.48, 0.72, 0.22); // warm amber table lamp
          } else if (r_lamp < 0.64) {
            lamp = vec3f(1.26, 0.92, 0.48); // soft tungsten
          } else if (r_lamp < 0.85) {
            lamp = vec3f(0.84, 0.98, 1.16); // cool kitchen/office lamp
          } else {
            lamp = vec3f(0.24, 0.56, 1.38); // television's blue glow
          }
          if (glass > 0.01 && detail > 0.001) {
            let win_p = vec2f(bay - 1.7, pane_up - size.z);
            // Cheap parallax back wall (1.6 m inside) + ceiling pendant lamp / TV wash (0 texture reads).
            var room_c = vec3f(0.06, 0.065, 0.07);
            var room_g = 0.45;
            if (wide < 0.36) {
              let back_p = win_p + ray * 1.60;
              let wall_tint = select(vec3f(0.26, 0.23, 0.19), vec3f(0.19, 0.22, 0.24), cur_kind > 0.5);
              let corner_ao = 1.0 - 0.52 * smoothstep(0.45, 1.35, length(back_p / vec2f(1.15, 0.95)));
              let ceil_d = length((back_p - vec2f(0.0, size.y * 0.74)) / vec2f(0.22, 0.14));
              let ceil_lamp = (1.0 - smoothstep(0.5, 1.1 + wide * 3.0, ceil_d)) * select(1.0, 0.0, is_tv);
              let cone = exp(-dot((back_p - vec2f(0.0, size.y * 0.35)) / vec2f(1.05, 1.25), (back_p - vec2f(0.0, size.y * 0.35)) / vec2f(1.05, 1.25)));
              let tv_wash = exp(-dot((back_p - vec2f(0.35 * (blind - 0.5), -0.25)) / vec2f(0.85, 0.75), (back_p - vec2f(0.35 * (blind - 0.5), -0.25)) / vec2f(0.85, 0.75)));
              // Subtle dark furniture/headboard silhouette along lower room wall.
              let furn_sil = step(back_p.y, -size.y * 0.35 + 0.22 * blind) * band(back_p.x, (blind - 0.5) * 0.7, 0.48, wide);
              room_c = wall_tint * corner_ao * (1.0 - 0.65 * furn_sil);
              room_g = select(0.32 + 0.62 * cone + 1.35 * ceil_lamp, 0.22 + 0.95 * tv_wash, is_tv) * (1.0 - 0.55 * furn_sil);
            }
            // Half-down roller blind (~45%), parted side curtains (~30%), or open glass (~25%).
            let cloth_p = win_p + ray * 0.22;
            var cloth = 0.0;
            var cloth_c = vec3f(0.34, 0.31, 0.26);
            var blind_trans = 0.28;
            if (cur_kind < 0.46) {
              let drop_y = size.y * (0.15 + 0.65 * blind) - size.y * 0.20;
              cloth = smoothstep(drop_y - wide, drop_y + wide, cloth_p.y);
              let slats = 0.86 + 0.14 * band(fract(cloth_p.y / 0.055) * 0.055, 0.027, 0.012, wide);
              cloth_c = mix(vec3f(0.38, 0.35, 0.30), vec3f(0.28, 0.27, 0.25), step(0.5, blind)) * slats;
              blind_trans = 0.34;
            } else if (cur_kind < 0.76) {
              let fold = 0.76 + 0.24 * sin(cloth_p.x * 24.0 + blind * 6.0);
              cloth = smoothstep(-wide, wide, abs(cloth_p.x) - size.x * (0.38 + 0.38 * blind));
              cloth_c = mix(vec3f(0.24, 0.16, 0.12), vec3f(0.22, 0.26, 0.28), step(0.5, blind)) * fold;
              blind_trans = 0.16;
            }
            // Occasional potted plant sitting on the inner windowsill (only when close).
            var plant_m = 0.0;
            var plant_c = vec3f(0.08, 0.16, 0.06);
            if (wide < 0.14 && fract(r_bright * 7.3) < 0.24) {
              let px = cloth_p.x - select(-0.42, 0.42, blind > 0.5) * size.x;
              let py = cloth_p.y + size.y;
              let pot = band(px, 0.0, 0.085, wide) * band(py, 0.09, 0.09, wide);
              let foliage = 1.0 - smoothstep(0.11, 0.16 + wide, length(vec2f(px * 0.85, (py - 0.27) * 1.1)));
              plant_m = clamp(pot + foliage, 0.0, 1.0) * (1.0 - cloth * 0.8);
              plant_c = mix(vec3f(0.28, 0.12, 0.06), vec3f(0.07, 0.18, 0.06), foliage);
            }
            let day_dim = mix(1.0, 0.42, 1.0 - evening());
            furnishing = mix(room_c, cloth_c, cloth) * day_dim * detail;
            furnishing = mix(furnishing, plant_c * day_dim, plant_m * detail);
            warm_glow = lit_ev * detail * room_g * mix(1.0, blind_trans, cloth) * (1.0 - 0.85 * plant_m);
          }
          let sill = band(up, size.z - size.y - 0.09, 0.09, wide) * band(bay, 1.7, size.x + 0.18, wide);
          albedo *= 1.0 + 0.42 * sill * top * close;
          if (street) {
            // Snow lies along every sill, and dark water stains streak beneath its corners.
            let heap = 0.055 + 0.05 * chance(mixed(room, 744u)) + 0.02 * (bay - 1.7);
            let lies = band(up, size.z - size.y + heap - 0.02, heap, wide) * band(bay, 1.7, size.x + 0.14, wide) * top * land.look.w * min(1.0, 0.16 / wide);
            albedo = mix(albedo, SNOW * 0.92, lies);
            glass *= 1.0 - lies;
            let s_drip = band(abs(abs(bay - 1.7) - size.x), 0.0, 0.12, wide) * smoothstep(size.z - size.y - 0.72, size.z - size.y - 0.12, up) * step(up, size.z - size.y - 0.08) * top;
            albedo *= 1.0 - 0.26 * s_drip * close;
            // Occasional window air-conditioner box seated on the sill (~15% of upper windows).
            if (wide < 0.20 && hash_f(rh, 24u) < 0.15 && top > 0.5) {
              let ac_x = select(1.7 - size.x + 0.32, 1.7 + size.x - 0.32, blind > 0.5);
              let ac_y = size.z - size.y + 0.20;
              let ac_box = band(bay, ac_x, 0.28, wide) * band(up, ac_y, 0.19, wide);
              let ac_grill = band(bay, ac_x, 0.22, wide) * band(up, ac_y, 0.13, wide);
              let ac_slat = band(fract(up / 0.045) * 0.045, 0.022, 0.012, wide);
              let ac_sh = band(bay, ac_x + 0.05, 0.30, wide) * band(up, ac_y - 0.24, 0.06, wide);
              albedo *= 1.0 - 0.40 * ac_sh * close;
              albedo = mix(albedo, vec3f(0.44, 0.45, 0.44), ac_box * close);
              albedo = mix(albedo, vec3f(0.14, 0.15, 0.16) * (0.72 + 0.50 * ac_slat), ac_grill * close);
              glass *= 1.0 - ac_box * close;
            }
          }
          }
          // Exterior wrought-iron fire escape (balcony landings, pickets & zig-zag stairs) on ~30% of multi-storey blocks.
          if (!PACIFIC && !stair_tower && in.wall.y >= 9.5 && y >= 3.55 && y <= in.wall.y - 1.0 && wide < 0.24) {
            let fe_h = mixed(vec2i(i32(in.wall.w * 9000.0), i32(face_side * 19.0)), 751u);
            if (hash_f(fe_h, 0u) < 0.32 && in.wall.x >= 7.0) {
              let fe_u = mix(2.2, in.wall.x - 2.2, hash_f(fe_h, 8u));
              let dx_fe = u - fe_u;
              let fe_w = 1.65;
              let in_fe = band(dx_fe, 0.0, fe_w, wide);
              if (in_fe > 0.01) {
                let fe_fade = 1.0 - smoothstep(0.12, 0.24, wide);
                let deck = band(up, 0.62, 0.065, wide) * in_fe;
                let rail_top = band(up, 1.54, 0.04, wide) * in_fe;
                let picket = band(fract(dx_fe / 0.22) * 0.22, 0.11, 0.02, wide) * band(up, 1.08, 0.46, wide) * in_fe;
                let floor_n = floor(y / floors);
                let dir_s = select(-1.0, 1.0, fract(floor_n * 0.5) < 0.25);
                let stair_y = 0.62 + ((dx_fe * dir_s + fe_w) / (2.0 * fe_w)) * floors;
                let stair = band(up, stair_y, 0.065, wide) * in_fe;
                let iron = clamp(deck + rail_top + picket * 0.85 + stair, 0.0, 1.0) * fe_fade;
                let sh_deck = band(up, 0.48, 0.08, wide) * band(dx_fe - 0.12, 0.0, fe_w, wide);
                albedo *= 1.0 - 0.35 * sh_deck * fe_fade;
                albedo = mix(albedo, vec3f(0.038, 0.042, 0.046), iron);
                glass *= 1.0 - iron;
              }
            }
          }
        }
        // Keep window panes optically flat so brick/siding/steel wall normal relief never ripples glass reflections.
        if (glass > 0.001) {
          n = normalize(mix(n, wall_n, glass));
        }
        // Vertical rainwater downpipe + cast shadow + straps near the edge of each commercial unit.
        if (street && !tall_block && in.wall.x >= 5.5) {
          let pipe_u = select(0.24, in.wall.x - 0.24, front.own.x > 0.5);
          let pipe = band(u, pipe_u, 0.048, wide) * step(0.18, y) * step(y, in.wall.y - 0.22);
          let p_sh = band(u, pipe_u + 0.09, 0.055, wide) * step(0.18, y) * step(y, in.wall.y - 0.22);
          let strap = band(fract(y / 1.75) * 1.75, 0.0, 0.03, wide) * band(u, pipe_u, 0.07, wide);
          albedo *= 1.0 - 0.42 * p_sh * close;
          albedo = mix(albedo, vec3f(0.32, 0.34, 0.35), pipe * close);
          albedo = mix(albedo, vec3f(0.10, 0.11, 0.12), strap * close);
        }
        if (PACIFIC && in.wall.x < 3. && in.wall.y > 6.) {
          glass = band(fract(y/2.8)*2.8,1.4,1.1,wide)*band(u,in.wall.x*0.5,in.wall.x*0.5-0.1,wide);
        }
      }
      }
    } else if (in.build == CAR) {
      // Wheels, arches, bumpers, headlights and taillights.
      albedo = mix(albedo, vec3f(0.014), band(y, 0.0, 0.30, wide));
      if (in.wall.x > 3.0) {
        let hub = vec2f(min(abs(u - 0.95), abs(u - 3.75)), y - 0.33);
        albedo = mix(albedo, vec3f(0.012), clamp((0.40 - length(hub)) / wide + 0.5, 0.0, 1.0));
        albedo = mix(albedo, vec3f(0.32), clamp((0.20 - length(hub)) / wide + 0.5, 0.0, 1.0));
        // Subtle door seam and lower rocker trim.
        let seam = band(u, 2.35, 0.025, wide) * smoothstep(0.15, 0.03, wide);
        albedo *= 1.0 - 0.25 * seam;
      } else {
        // Front/rear lamps + dark bumper strip + number plate rectangle.
        albedo = mix(albedo, vec3f(0.05), band(y, 0.36, 0.10, wide));
        let lamp_c = select(vec3f(0.45, 0.04, 0.03), vec3f(0.75, 0.72, 0.60), in.n.z > 0.0);
        albedo = mix(albedo, lamp_c, band(y, 0.72, 0.09, wide) * band(abs(u - 0.92), 0.72, 0.19, wide));
        albedo = mix(albedo, vec3f(0.65, 0.64, 0.60), band(y, 0.56, 0.07, wide) * band(u, 0.92, 0.16, wide));
      }
    } else if (in.build == CABIN) {
      glass = 1.0;
    } else if (in.build == HOUSE || in.build == TRAILER) {
      let trim = select(vec3f(0.68, 0.67, 0.63), vec3f(0.22, 0.20, 0.18), in.wall.w > 0.78);
      if (RICH) {
        // Horizontal clapboard siding (75%) or vertical Alaskan board-and-batten (25%).
        if (in.build == HOUSE && in.wall.w < 0.25) {
          let batten = band(fract(u / 0.32) * 0.32, 0.0, 0.035, wide) * smoothstep(0.16, 0.03, wide);
          albedo *= 1.0 - 0.16 * batten;
        } else {
          let lap = fract(y / 0.22) * 0.22;
          let lap_shadow = band(lap, 0.025, 0.032, wide) * smoothstep(0.12, 0.035, wide);
          let lap_hi = band(lap, 0.18, 0.03, wide) * smoothstep(0.12, 0.035, wide);
          albedo *= 1.0 - 0.24 * lap_shadow + 0.08 * lap_hi;
        }
        // Colour variation follows individual boards. Fade the fine
        // fibres before a board spans less than a few screen pixels.
        if (wide < 0.13 && y>0.52) {
          let vertical = in.build == HOUSE && in.wall.w < 0.25;
          let timber = select(in.at,in.at.yx,vertical);
          let course = i32(floor(timber.y/select(0.22,0.32,vertical)));
          let tone = chance(mixed(vec2i(course,i32(in.wall.w*8192.)),781u));
          let grain = textureSampleLevel(strokes,repeats,timber/vec2f(9.,1.4)+in.wall.w,log2(max(wide*365.,1.))).rg;
          let wear = (1.-smoothstep(0.02,0.13,wide));
          let splash = (1.-smoothstep(0.55,1.13,y))*(0.04+0.18*grain.g);
          albedo *= 1.+wear*((tone-0.5)*0.14+(grain.r-0.5)*0.34-splash);
        }
      }
      // Poured concrete foundation / stem wall (or trailer skirting) at the base, plus sill trim.
      let base_h = select(0.52, 0.45, in.build == TRAILER);
      if (y < base_h + 0.08) {
        let skirt = smoothstep(base_h + 0.04, base_h - 0.04, y);
        let fond = vec3f(0.25, 0.245, 0.232) * mix(0.76, 1.0, smoothstep(0.0, 0.30, y));
        albedo = mix(albedo, fond, skirt);
        albedo = mix(albedo, trim, band(y, base_h + 0.03, 0.04, wide) * close);
      }
      // Crisp vertical corner trim boards and horizontal eaves fascia board.
      let corner_trim = max(band(u, 0.0, 0.15, wide), band(u, in.wall.x, 0.15, wide));
      let gable = in.build == HOUSE && (in.wall.z == -3. || in.wall.z == -4. || in.wall.z == -7.);
      let below = house_clearance(in);
      let fascia_trim = band(below, 0.12, 0.13, wide);
      albedo = mix(albedo, trim, max(corner_trim, fascia_trim) * close);
      // Winter string of small coloured lights along the eaves of about one house in five, lit from dusk.
      let eaves_dusk = evening();
      if (!FAR && in.build == HOUSE && land.look.w > 0.0 && eaves_dusk > 0.0 && in.wall.z != -7.
          && fract(in.wall.w * 11.37) < 0.20) {
        let dist_fade = 1.0 - smoothstep(165.0, 260.0, length(in.p));
        if (dist_fade > 0.0 && below > -0.05 && below < 0.48) {
          let pitch = 0.46;
          let idx = i32(floor(u / pitch));
          let cell_u = fract(u / pitch) * pitch - 0.5 * pitch;
          let sag = 0.15 + 0.045 * (1.0 - cos(fract(u / (pitch * 2.0)) * 6.283185));
          let d_bulb = length(vec2f(cell_u, below - sag));
          let core = 1.0 - smoothstep(0.024, 0.052 + wide * 0.45, d_bulb);
          let halo = exp(-dot(vec2f(cell_u, below - sag) / 0.16, vec2f(cell_u, below - sag) / 0.16));
          let edge_cut = smoothstep(0.10, 0.28, u) * smoothstep(0.10, 0.28, in.wall.x - u);
          let bulb_c = eaves_bulb(u32(max(idx, 0) + i32(in.wall.w * 50.0)));
          eaves_glow += bulb_c * (core * 1.9 + halo * 0.16) * eaves_dusk * dist_fade * edge_cut;
        }
      }
      // Project the 45 cm overhang down the long wall. When sunlight
      // rakes across the facade the nearer gable end limits its shadow.
      if (in.build==HOUSE && (in.wall.z>=-2. || in.wall.z == -6. || in.wall.z == -8.) && y>0.) {
        let toward = dot(n,frame.sun.xyz);
        let along = dot(vec2f(n.z,-n.x),frame.sun.xz);
        let edge = select(u,in.wall.x-u,along>0.)+0.45;
        let travel = min(0.45/max(toward,0.001),edge/max(abs(along),0.001));
        let lip = min(0.45,travel*max(toward,0.))*0.63;
        let shade = lip+travel*max(frame.sun.y,0.);
        let penumbra = 0.035+wide;
        direct = mix(1.,smoothstep(shade-penumbra,shade+penumbra,below),close);
        ambient = mix(1.,0.50+0.50*smoothstep(0.,0.85,below),close);
      }
      // The rake shades the end wall. The local wall seed keeps both ends
      // of the same house in the same finish, even across a camera cut.
      if (gable) {
        ambient *= mix(1., 0.55 + 0.45 * smoothstep(0., 0.72, below), close);
        let shade = 0.45 * max(frame.sun.y, 0.) / max(dot(n, frame.sun.xyz), 0.12);
        direct *= mix(1., smoothstep(shade-wide, shade+wide, below), close);
        let h = y-in.wall.y;
        if (!FAR && h > -0.6 && in.pitch > 0. && wide < 0.65) {
          let x = u-in.wall.x*0.5;
          let rise = in.pitch*in.wall.x*0.5;
          let style = fract(in.wall.w*13.17);
          let detail = 1.-smoothstep(0.19,0.65,wide);
          let field = smoothstep(-wide,wide,h)*smoothstep(0.13-wide,0.13+wide,below);
          // Painted vertical boards or weathered cedar shakes over a drip cap.
          var finish = select(albedo*0.80,vec3f(0.25,0.128,0.064),style < 0.34);
          if (style > 0.62) { finish = mix(albedo,vec3f(0.057,0.107,0.13),0.76); }
          if (RICH && wide < 0.19) {
            let row = floor(h/0.24);
            let shake = style < 0.34;
            let plank = (x+select(0.,row*0.137,shake))/select(0.33,0.25,shake);
            let grain = fract(floor(plank)*0.618+select(0.,row*0.39,shake)+style);
            let seam = band(fract(plank),0.5,0.45,wide/0.30);
            let lap = select(0.,band(fract(h/0.24),0.10,0.10,wide/0.24),shake);
            finish *= 1.+(1.-smoothstep(0.045,0.19,wide))*((grain-0.5)*0.20-0.22*(1.-seam)-0.28*lap);
          }
          albedo = mix(albedo,finish,field*detail);
          albedo *= 1.-0.32*band(h,-0.16,0.09,wide)*detail;
          albedo = mix(albedo,trim,band(h,0.,0.09,wide)*detail);
          // Size the opening from the actual roof slope so its casing
          // clears the rake even on a narrow roof. Leave joined end walls solid.
          if (rise > 1.45 && in.wall.z != -7.) {
            let opening = fract(in.wall.w*37.71);
            let pane = opening > 0.60 && rise > 2.15;
            let span = min(select(0.38,0.65,pane),0.19*rise);
            let at = vec2f(x,h-rise*0.40);
            let box_edge = max(abs(at.x),abs(at.y)*select(1.17,0.86,pane));
            let edge = select(box_edge,length(at),pane && opening > 0.88);
            let rim = band(edge,0.,span+0.095,wide);
            let hole = band(edge,0.,span,wide);
            var bar = 0.34;
            if (pane) {
              bar = max(band(x,0.,0.043,wide),band(at.y,0.,0.043,wide));
              glass = hole*(1.-bar)*detail;
            } else if (RICH) {
              bar = mix(0.34,band(fract(at.y/0.10),0.5,0.22,wide/0.10),1.-smoothstep(0.025,0.10,wide));
            }
            albedo = mix(albedo,trim,rim*detail);
            albedo = mix(albedo,mix(vec3f(0.028),trim*0.76,bar),hole*detail);
          }
        }
      }
      // Windows, front entry door, and panelled garage door per wall bay.
      // Centre whole bays between the corners, including on short walls.
      let far = max(1.,floor(in.wall.x/3.2+0.5));
      let bay_w = in.wall.x/far;
      let cell = floor(u / bay_w);
      let floor_idx = floor((y - base_h) / 2.8);
      let up = fract(max(y - base_h, 0.0) / 2.8) * 2.8;
      let bx = fract(u / bay_w) * bay_w;
      let r = chance(mixed(vec2i(i32(cell) + i32(in.wall.w * 9000.0), i32(max(floor_idx, 0.))+17*i32(in.wall.z)), 711u));
      let door_bay = select(floor(far * 0.5),0.,in.wall.z == -5.);
      let short_home = in.build == HOUSE && in.wall.y < base_h + 2.30;
      let sill = select(1.50, min(1.30, in.wall.y - base_h - 0.83), short_home);
      let fits_bay = step(cell + 1.0, far) * step(0.0, cell);
      // Put the front entry door on at most one face of each house (chosen deterministically from its orientation).
      let front_face = in.wall.z == -1. || in.wall.z == -5. || in.wall.z == -8.;
      if (in.build == HOUSE && in.wall.z == -6. && in.wall.y >= 2.35) {
        // Attached garage front face: centred one-car or two-car panelled door with top window lites.
        let door_half = select(min(1.38, in.wall.x * 0.5 - 0.45), min(2.35, in.wall.x * 0.5 - 0.55), in.wall.x >= 5.2);
        let door_h = min(2.15, in.wall.y - 0.25);
        let gx = u - in.wall.x * 0.5;
        let g_outer = band(gx, 0.0, door_half + 0.10, wide) * band(y, door_h * 0.5 + 0.05, door_h * 0.5 + 0.05, wide);
        let g_inner = band(gx, 0.0, door_half, wide) * band(y, door_h * 0.5, door_h * 0.5, wide);
        let sec_line = band(fract(y / 0.53) * 0.53, 0.0, 0.025, wide) * close;
        let top_win = band(y, door_h - 0.28, 0.15, wide) * band(fract((gx + door_half) / 0.85) * 0.85, 0.425, 0.26, wide) * g_inner;
        let panel_shade = mix(0.84, 1.0, smoothstep(0.0, 0.45, y));
        albedo = mix(albedo, trim, g_outer * (1.0 - g_inner));
        albedo = mix(albedo, vec3f(0.58, 0.57, 0.54) * panel_shade * (1.0 - 0.22 * sec_line), g_inner);
        glass = max(glass, top_win);
      } else if (in.build == HOUSE && front_face && y < base_h + 2.8 && abs(cell - door_bay) < 0.5
          && fits_bay > 0.5 && in.wall.x >= 5.5 && in.wall.y >= base_h + 2.16) {
        // The porch landing meets this threshold. On bare foundations show the step and its nosing.
        let step_face = band(bx, bay_w*0.5, 0.74, wide) * band(y, base_h-0.09, 0.09, wide);
        let nosing = band(bx, bay_w*0.5, 0.77, wide) * band(y, base_h-0.025, 0.025, wide);
        albedo = mix(albedo, vec3f(0.16, 0.145, 0.12), step_face);
        albedo = mix(albedo, vec3f(0.38, 0.35, 0.30), nosing * close);
        // Recessed residential front entry door with white casing, raised panel relief, and small upper glass lite.
        let casing = band(bx, bay_w * 0.5, 0.58, wide) * band(y, base_h + 1.08, 1.08, wide);
        let leaf = band(bx, bay_w * 0.5, 0.47, wide) * band(y, base_h + 1.04, 1.04, wide);
        let door_c = select(select(vec3f(0.24, 0.06, 0.045), vec3f(0.055, 0.10, 0.18), in.wall.w > 0.35), vec3f(0.14, 0.095, 0.055), in.wall.w > 0.70);
        let panel = band(bx, bay_w * 0.5, 0.30, wide) * band(y, base_h + 0.62, 0.34, wide);
        let lite = band(bx, bay_w * 0.5, 0.28, wide) * band(y, base_h + 1.56, 0.30, wide);
        albedo = mix(albedo, trim, casing * (1.0 - leaf));
        albedo = mix(albedo, door_c * (1.0 - 0.20 * panel * close), leaf);
        glass = max(glass, lite * leaf);
        if (RICH) {
          let latch = vec2f(bx-bay_w*0.5+0.38,y-base_h-1.01);
          let plate = band(latch.x,0.,0.04,wide)*band(latch.y,0.,0.105,wide);
          let lever = band(latch.x,0.052,0.075,wide)*band(latch.y,0.021,0.019,wide);
          albedo = mix(albedo,vec3f(0.052,0.045,0.037),plate*close);
          albedo = mix(albedo,vec3f(0.63,0.44,0.19),lever*close);
        }
        // The jamb shades only the recessed edge of the door. Some lots
        // have no canopy, so never bake a rectangular shadow onto siding.
        let offset = bx-bay_w*0.5;
        let recess = max(abs(offset)-0.47,y-base_h-2.08);
        let jamb = smoothstep(-0.067,0.,recess)*leaf;
        let bead = band(offset,0.,0.315,wide)*band(y,base_h+1.56,0.34,wide)-lite;
        albedo *= 1.-0.46*jamb*close;
        albedo = mix(albedo,trim*0.77,max(0.,bead)*close);
        let kick = band(offset,0.,0.405,wide)*band(y,base_h+0.105,0.067,wide);
        albedo = mix(albedo,vec3f(0.21,0.195,0.16),kick*close);
        // Dusk porch sconce and warm light wash on the siding beside the front door.
        let dusk = evening();
        if (dusk > 0.0) {
          let sconce = band(offset, 0.68, 0.085, wide) * band(y, base_h + 1.56, 0.13, wide);
          let bulb = band(offset, 0.68, 0.055, wide) * band(y, base_h + 1.56, 0.085, wide);
          albedo = mix(albedo, vec3f(0.05, 0.05, 0.055), sconce * close);
          albedo = mix(albedo, vec3f(0.95, 0.78, 0.45), bulb * close);
          let reach = vec2f(offset - 0.55, y - (base_h + 1.45)) / vec2f(1.35, 1.55);
          lamplight = max(lamplight, dusk * (0.48 * exp(-dot(reach, reach)) + 2.4 * bulb));
        }
      } else if (in.build == HOUSE && (in.wall.z == -1. || in.wall.z == -5.) && cell == far-1. && bay_w >= 3. && r > 0.68 && y < base_h + 2.8 && fits_bay > 0.5 && in.wall.x > 8.5 && in.wall.y >= 2.55) {
        // Panelled residential garage door with 4 horizontal sections, top windows, and white trim.
        let g_outer = band(bx, bay_w * 0.5, 1.38, wide) * band(y, 1.15, 1.15, wide);
        let g_inner = band(bx, bay_w * 0.5, 1.28, wide) * band(y, 1.10, 1.10, wide);
        let sec_line = band(fract(y / 0.55) * 0.55, 0.0, 0.025, wide) * close;
        let top_win = band(y, 1.92, 0.16, wide) * band(fract(bx / 0.62) * 0.62, 0.31, 0.20, wide) * g_inner;
        albedo = mix(albedo, trim, g_outer * (1.0 - g_inner));
        albedo = mix(albedo, vec3f(0.58, 0.57, 0.54) * (1.0 - 0.22 * sec_line), g_inner);
        glass = max(glass, top_win);
      } else if (in.wall.z != -7. && floor_idx >= 0. && base_h + floor_idx*2.8 + sill + 0.80 <= in.wall.y
          && sill >= 0.85 && bay_w >= 2.1 && fits_bay > 0.5 && (r >= 0.24 || cell == 0.)) {
        // Framed residential window with sill shadow, white casing, and cross mullions.
        let win_w = min(0.48 + 0.34 * r, bay_w * 0.5 - 0.34);
        let win_h = 0.58;
        let outer = band(up, sill, win_h + 0.10, wide) * band(bx, bay_w * 0.5, win_w + 0.10, wide);
        let inner = band(up, sill, win_h, wide) * band(bx, bay_w * 0.5, win_w, wide);
        let sill_shadow = band(up, sill - win_h - 0.14, 0.06, wide) * band(bx, bay_w * 0.5, win_w + 0.14, wide);
        let mull_v = band(bx, bay_w * 0.5, 0.04, wide) * close;
        let mull_h = band(up, sill, 0.04, wide) * close;
        let mullions = max(mull_v, mull_h);
        albedo *= 1.0 - 0.30 * sill_shadow * close;
        albedo = mix(albedo, trim, outer * (1.0 - inner) * close);
        albedo = mix(albedo, trim * 0.92, inner * mullions);
        glass = inner * (1.0 - 0.90 * mullions);
        if (fract(r * 13.7) > 0.72) { warm_glow = glass * (1.-smoothstep(0.14,0.32,frame.sun.y)); }
        // Follow the sightline from the glass to a cloth layer behind
        // the frame. Keep glints on the pane when the room is occluded.
        if (RICH && glass > 0. && wide < 0.14) {
          let detail = 1.-smoothstep(0.035,0.14,wide);
          let ray = vec2f(dot(v.xz, vec2f(n.z,-n.x)),v.y)/max(0.14,-dot(v,n));
          let pane_at = vec2f(bx-bay_w*0.5,up-sill);
          let inset = abs(pane_at + ray*0.105)-vec2f(win_w,win_h);
          reveal = 1.-detail*smoothstep(-0.07,0.,max(inset.x,inset.y));
          let cloth = pane_at + ray*0.34;
          let folds = abs(fract(cloth.x*8.+r)-0.5);
          let curtain = smoothstep(-wide,wide,abs(cloth.x)-win_w*(0.46+0.44*r)+cloth.y*0.1);
          let blind = smoothstep(-wide,wide,cloth.y-(fract(7.*r)*0.68-0.12));
          let slat = band(fract(cloth.y/0.067),0.5,0.14,wide/0.067);
          let linen = mix(vec3f(0.18,0.116,0.069),vec3f(0.11,0.145,0.16),step(0.51,r));
          let cloth_mask = select(curtain,blind,fract(r*5.3)>0.55);
          let tone = select(0.48+folds,0.92-0.38*slat,fract(r*5.3)>0.55);
          furnishing = linen*detail*cloth_mask*mix(0.8,tone,1.-smoothstep(0.018,0.08,wide));
          warm_glow *= 1.-detail*cloth_mask*0.80;
          if (wide<0.075) {
            let near = 1.-smoothstep(0.022,0.075,wide);
            // A shaded return wall and a bookcase against the far wall. Keep
            // the shelf behind the cloth and let it disappear past the jamb.
            let back = pane_at+ray*2.45;
            let span = max(abs(back.x)/1.58,abs(back.y+0.1)/1.26);
            let room = (1.-smoothstep(0.68,1.,span))*(1.-cloth_mask)*near;
            let shelf = back.x+0.68-1.36*fract(r*7.);
            let level = (back.y+0.48)/0.38;
            let row = fract(level)*0.38;
            let edge = band(shelf,0.,0.64,wide)*band(back.y,0.09,0.57,wide);
            let spine = shelf/(0.055+0.033*fract(floor(level)*0.41+r));
            let book = fract(floor(spine)*0.618+r+floor(level)*0.37);
            let height = 0.17+book*0.14;
            let books = band(row,height*0.5,height,wide)*band(fract(spine),0.5,0.43,wide/0.092);
            let ink = mix(vec3f(0.23,0.073,0.035),vec3f(0.048,0.14,0.18),fract(book*7.));
            let label = band(row,height-0.065,0.016,wide)*step(0.57,fract(book*5.));
            let cover = mix(ink,vec3f(0.45,0.34,0.18),label);
            let wood = vec3f(0.12,0.063,0.035)*(0.36+band(row,0.36,0.02,wide));
            furnishing += room*mix(vec3f(0.11,0.086,0.060),mix(wood,cover,books),edge);
            warm_glow *= 1.-near*(1.-cloth_mask)*(0.75-0.6*room*(1.-edge));
            let ledge = pane_at+ray*0.16+vec2f(0.,win_h-0.055);
            let ledge_mask = band(ledge.y,0.,0.046,wide);
            furnishing = mix(furnishing,trim*0.54,near*ledge_mask);
            warm_glow *= 1.-near*ledge_mask;
            if (fract(17.*r)<0.64 && ledge.y<0.54) {
              let at = ledge-vec2f(select(-0.45,0.45,r>0.52)*win_w,0.04);
              let plant = sill_objects(at,r,wide);
              furnishing = mix(furnishing,plant.rgb,plant.a*near);
              warm_glow *= 1.-plant.a*near;
            }
          }
        }
      }
    } else if (in.build == CONTAINER) {
      albedo *= 1.0 - 0.28 * band(fract(u / 0.28) * 0.28, 0.14, 0.06, wide) * smoothstep(0.25, 0.05, wide);
      albedo *= 1.0 - 0.35 * band(y, 0.0, 0.10, wide);
    } else if (!PACIFIC && (in.build == SHED || (in.build == BARN && in.wall.w > 0.6)) && in.wall.x > 11.0 && in.wall.y > 3.4) {
      let wall = works_wall(in.at, in.wall.xy, in.ground, albedo, i32(in.wall.w * 900.0 + floor(n.x * 3.0 + 0.5) + 8.0), wide);
      albedo = wall.paint;
      glass = wall.glass;
      warm_glow = evening() * wall.glow;
      lamplight = evening() * wall.lit;
    } else if (in.build == SHED || in.build == HANGAR || in.build == BARN) {
      albedo *= 1.0 - 0.16 * band(fract(u / 1.0), 0.5, 0.12, wide) * smoothstep(0.8, 0.2, wide);
      if (in.build == SHED) {
        albedo = mix(albedo, vec3f(0.25, 0.245, 0.235), step(y, 0.50));
      }
      if (in.build == HANGAR) {
        // A dark foot, a coloured band under the eaves, and windows high in the long walls.
        albedo *= mix(0.72, 1.0, smoothstep(0.9, 1.1, y));
        albedo = mix(albedo, vec3f(0.060, 0.085, 0.135), band(y, in.wall.y - 0.9, 0.5, wide));
        if (in.wall.x > 45.0) { glass = 0.8 * band(y, in.wall.y * 0.62, 0.8, wide) * band(fract(u / 6.0) * 6.0, 3.0, 1.9, wide); }
        // A door for people, and a lamp's worth of light over it.
        albedo = mix(albedo, vec3f(0.055, 0.075, 0.105), band(y, 1.05, 1.05, wide) * band(fract(u / 24.0) * 24.0, 4.0, 0.5, wide));
      }
      // Doors in the ends.
      let short = in.wall.x < 90.0;
      let door = select(4.2, min(in.wall.y - 0.8, 14.0), in.build == HANGAR);
      let middle = abs(u - in.wall.x * 0.5);
      let gap = select(2.2, in.wall.x * 0.42, in.build == HANGAR);
      if (short && in.build == HANGAR) {
        // Leaves that slide past one another, each with a small window, and the rail they hang from.
        let leaf = fract((u - in.wall.x * 0.5) / 5.4 + 0.5) * 5.4;
        let inside = band(middle, 0.0, gap, wide) * band(y, 0.0, door, wide);
        let n_leaf = floor((u - in.wall.x * 0.5) / 5.4 + 0.5);
        let panel = mix(vec3f(0.43, 0.435, 0.42), vec3f(0.36, 0.365, 0.36), fract(n_leaf * 0.5) * 2.0) * (1.0 - 0.45 * band(leaf, 0.0, 0.12, wide)) * (1.0 - 0.12 * band(fract(y / 2.2) * 2.2, 0.0, 0.08, wide));
        albedo = mix(albedo, panel, inside);
        albedo = mix(albedo, vec3f(0.05), band(y, door, 0.18, wide) * band(middle, 0.0, gap + 1.0, wide));
        glass = max(glass, inside * band(leaf, 2.7, 0.9, wide) * band(y, 3.1, 0.55, wide));
      } else if (short) { albedo = mix(albedo, albedo * select(vec3f(0.45), vec3f(0.60, 0.62, 0.65), in.build == HANGAR), band(middle, 0.0, gap, wide) * band(y, 0.0, door, wide)); }
    }
    glass *= fade;
    // Windows too small to draw are still dark, and still shine.
    if (in.build == TOWER) { glass = mix(tower_glass(in.wall.w), glass, fade); }
    if (in.build == BLOCK || in.build == SHOP_BOARDED) { albedo *= mix(0.66, 1.0, fade); glass = max(glass, 0.26 * evening() * (1.0 - fade)); }
  } else if (in.build == TOWER) {
    glass = tower_glass(in.wall.w);
  } else if (in.build == BLOCK || in.build == SHOP_BOARDED) {
    albedo *= 0.66;
    glass = 0.26 * evening();
  }
  if (in.build == CABIN && !roof) {
    // Dark glass in a painted frame: a rail over it, a pillar at each corner and one between the doors.
    let u = in.at.x;
    let ends = max(band(u, 0.0, 0.11, wide), band(u, in.wall.x, 0.11, wide));
    let doors = band(u, in.wall.x * 0.52, 0.05, wide) * step(2.0, in.wall.x);
    let pane = band(in.at.y, 0.21, 0.19, wide) * (1.0 - max(ends, doors));
    albedo = mix(albedo, vec3f(0.018, 0.022, 0.026), pane);
    glass = pane;
  }
  if ((in.build == CABIN || in.build == CAR) && !roof && in.wall.w > 0.30) {
    // The edge of the snow that lies on it.
    let lip = band(in.at.y, in.wall.y, select(0.05, 0.04, in.build == CAR), wide);
    albedo = mix(albedo, SNOW * 0.90, lip * land.look.w);
  }
  if (roof && land.look.w > 0.0) {
    // A winter's snow, settled in soft folds, thin along the ridge and gone in places where the wind or the heat has had it.
    let fold = textureSampleLevel(strokes, repeats, in.at / vec2f(21.0, 13.0) + in.wall.w * 7.0, log2(max(wide * 39.0, 1.0))).rg;
    let pitched = in.build == HOUSE || in.build == TRAILER || in.build == BARN || in.build == SHED;
    let thin = select(0.0, smoothstep(0.60, 0.74, fold.r * 0.7 + fold.g * 0.3 + 0.16 * smoothstep(1.2, 0.0, in.at.y)), pitched && in.wall.w > 0.45);
    if (in.build == HOUSE && !FAR) {
      // Broad folds stay visible after the shingle courses have faded.
      albedo *= 0.96 + 0.08 * fold.r;
    } else {
      // Some of the cars have been out today.
      let out = (in.build == CAR || in.build == CABIN) && in.wall.w <= 0.30;
      albedo = snowed(albedo, n.y, 0.96 * (1.0 - 0.85 * thin) * select(1.0, 0.12, out));
    }
    n = normalize(n + vec3f(fold.r - 0.5, 0.0, fold.g - 0.5) * 0.55 * (1.0 - smoothstep(0.3, 2.5, wide)));
  }
  if (PACIFIC && !FAR && !roof && in.build == BLOCK && wide < 0.24) {
    let ledge = band(fract(in.at.y / 3.4)*3.4,0.15,0.11,wide);
    let canopy = band(in.at.y,3.15,0.32,wide);
    let stripes = step(0.5,fract(in.at.x*1.6));
    let cloth = mix(vec3f(0.18,0.09,0.05),vec3f(0.06,0.23,0.25),in.wall.w);
    albedo = mix(albedo, mix(cloth,vec3f(0.85,0.76,0.6),stripes),canopy);
    albedo = mix(albedo,vec3f(0.78,0.81,0.84),ledge*land.look.w);
    if (in.wall.w > 0.5 && in.at.y > 3.5) {
      let rail = band(fract(in.at.y / 3.4)*3.4,1.05,0.045,wide);
      let bars = band(fract(in.at.x*4.),0.5,0.08,wide*4.);
      albedo = mix(albedo,vec3f(0.09),max(rail,bars*band(fract(in.at.y/3.4)*3.4,0.6,0.45,wide)));
    }
  }
  if (!roof && (in.build == BLOCK || in.build == SHOP_BOARDED || in.build == TOWER)) {
    // A projecting coping, its dark underside and the shadow down the wall.
    let below = in.wall.y - in.at.y;
    let coping = band(below, 0.18, 0.18, wide);
    let cornice = band(below, 0.48, 0.07, wide);
    let detail = 1.0 - smoothstep(0.35, 1.8, wide);
    albedo = mix(albedo, vec3f(0.46, 0.45, 0.43), max(coping, cornice) * detail);
    let sunward = max(dot(n, frame.sun.xyz), 0.12);
    let shade = 0.36 + 0.24 * max(frame.sun.y, 0.0) / sunward;
    direct *= mix(1.0, smoothstep(shade - wide, shade + wide, below), detail);
    ambient *= 1.0 - 0.45 * band(below, 0.45, 0.14, wide) * detail;
    // The snow wraps over the coping. Keep its lower edge in shade.
    let snow = band(below, 0.12, 0.12, wide) * land.look.w * min(1.0, 0.48 / wide);
    albedo = mix(albedo, SNOW * mix(0.92, 0.64, smoothstep(0.08, 0.24, below)), snow);
    direct = mix(direct, 1.0, snow);
    glass *= 1.0 - band(below, 0.28, 0.28, wide);
  }
  // Snow resting on top of close commercial attachments (awnings, signboards, canopies, parapet caps, roof plant & props).
  if (roof && land.look.w > 0.0 && in.build >= AWNING && in.build <= CANOPY) {
    let no_snow = in.build == SHOP_PROP && (in.extra == 6u || in.extra == 7u || in.extra == 9u);
    let keep_snow = select(select(0.94, 0.55, in.build == SHOP_PROP && in.extra == 3u), 0.0, no_snow);
    albedo = snowed(albedo, n.y, keep_snow);
  }
  // Seen edge on under the eaves, a hand's breadth or two deep.
  if (!roof && land.look.w > 0.0 && (in.build == HOUSE || in.build == TRAILER)) {
    var lip = band(in.at.y, in.wall.y + 0.10, 0.24, wide) * step(in.at.y, in.wall.y + 0.35);
    if (in.build == HOUSE) {
      lip = band(house_clearance(in), 0.075, 0.075, wide) * (1.0 - smoothstep(0.16, 0.64, wide));
    }
    albedo = mix(albedo, SNOW * 0.90, lip * land.look.w);
  }
  // The foot of a wall sees less sky, and is splashed.
  let open = select(mix(0.62, 0.92, smoothstep(0.0, 5.0, in.at.y)), 1.0, roof);
  let sun = in.sun.rgb * jet_shadow(in.p) * direct;
  var color = albedo * (sun * max(dot(n, frame.sun.xyz), 0.0) + sky_light(n) * open * ambient);
  color += albedo * lamplight * vec3f(1.35, 0.88, 0.38);
  color += eaves_glow;
  if (glass > 0.0) {
    // Coated glass on a tower throws back much more of the sky than a shop window does.
    // Upstairs block windows show sky and the silhouette of the building opposite more than the room by day.
    let is_shop_win = in.build == BLOCK && in.at.y < 3.6 && in.wall.y <= 15.5;
    let is_upstairs = (in.build == BLOCK || in.build == SHOP_BOARDED) && in.at.y >= 3.55;
    let day = 1.0 - evening();
    let base_coat = select(select(0.05, 0.03, is_shop_win), 0.24, in.build == TOWER);
    let coat = select(base_coat, mix(0.06, 0.22, day), is_upstairs);
    var bright = window_sky(n,v,sun,coat,in.at.xy,i32(in.wall.w * 9000.0),wide) * select(1.0, 0.68, is_shop_win);
    if (is_upstairs && !FAR) {
      // Reflected roofline & dark facade of the building across the street below the reflected horizon.
      let refl = reflect(v, n);
      let opp_roof = 0.06 + 0.10 * sin(in.at.x * 0.17 + in.wall.w * 19.0) + 0.05 * step(0.5, fract(in.at.x * 0.06 + in.wall.w * 7.0));
      let opp = 1.0 - smoothstep(opp_roof - 0.03, opp_roof + 0.03, refl.y);
      let opp_win = band(fract(refl.y * 16.0), 0.5, 0.22, 0.08) * band(fract((in.at.x * 0.18 + refl.x * 2.5)), 0.5, 0.25, 0.08);
      let opp_col = mix(vec3f(0.11, 0.105, 0.10), vec3f(0.24, 0.26, 0.30), opp_win * 0.55) * sky_light(vec3f(0.0, 1.0, 0.0));
      let glancing = coat + (0.78 - coat) * pow(1.0 - max(-dot(n, v), 0.0), 5.0);
      bright = mix(bright, opp_col * glancing * 1.15, opp * (0.45 + 0.45 * day));
    }
    if ((in.build == TOWER || (in.build == BLOCK && (PACIFIC || wide >= 0.9))) && in.at.y > 4.2 && evening() > 0.0) {
      // Rooms with somebody in. Far off, where one cannot be told from the next, all share the light of those.
      let tall = select(3.4, 3.7, in.build == TOWER);
      // A room is as wide as its windows are apart.
      let broad = select(3.4, tower_room_width(tower_sort(in.wall.w)), in.build == TOWER);
      let room = mixed(vec2i(floor(vec2f(in.at.x / broad, in.at.y / tall))) + i32(in.wall.w * 9000.0) + i32(n.x * 40.0), 733u);
      let one = step(chance(room), 0.28) * (0.35 + 0.75 * chance(room >> 3u));
      warm_glow = evening() * 0.42 * mix(one, 0.20, smoothstep(0.9, 3.2, wide));
      let r_t = chance(room >> 5u);
      lamp = select(mix(vec3f(1.40, 0.76, 0.26), vec3f(0.92, 0.98, 1.12), step(0.66, r_t)), vec3f(0.28, 0.56, 1.28), r_t > 0.88);
      // The pyramid is dark glass, with a light at its point.
      if (PACIFIC && in.n.y > 0.1) { warm_glow = evening() * 1.6 * smoothstep(0.90, 0.94, in.at.y / in.wall.y); }
    }
    var interior = window_room(n,furnishing,lamp,warm_glow);
    if (SHOP && is_shop_win && wide < 0.18) {
      // Illuminate shop shelves, counters & merchandise with warm indoor lamplight instead of washing them out at dusk.
      let lit_room = (vec3f(0.018, 0.022, 0.026) + furnishing) * (sky_light(n) * 0.95 + lamp * warm_glow * 1.95) + lamp * warm_glow * 0.12;
      interior = mix(lit_room, interior, smoothstep(0.10, 0.18, wide));
    }
    color = mix(color, interior * reveal + bright, glass * 0.92);
  }
  if (PACIFIC && in.wall.w >= 36.) { color += albedo * 0.7 * evening(); }
  if (PACIFIC && in.wall.w == 35.) {
    color += albedo*3.*(1.-smoothstep(0.04,0.24,frame.sun.y));
  }
  if (in.wall.w < 0.) {
    let p = in.at;
    let grain = textureSampleLevel(strokes,repeats,p/vec2f(5.,1.),log2(max(wide*200.,1.))).r;
    let board = select(p.x,p.y,roof);
    let seam = band(fract(board/0.25),0.5,0.44,wide*4.);
    albedo = vec3f(0.17,0.082,0.038)*(0.55+grain)*mix(0.6,1.,seam);
    if (in.wall.w == -39.) { albedo *= 1.8; }
    if (in.wall.w == -40.) {
      let row = floor(p.y*3.);
      let mortar = min(fract(p.y*3.),fract(p.x*1.6+row*0.5));
      albedo = vec3f(0.46,0.42,0.36)*(0.65+grain)*mix(0.45,1.,smoothstep(0.,0.07+wide,mortar));
    }
    color = albedo*(sky_light(n)+sun*max(dot(n,frame.sun.xyz),0.));
    if (in.wall.w <= -43.) {
      var trim = vec3f(0.13,0.36,0.39);
      if (place.y > 30000.) { trim = vec3f(0.64,0.16,0.055); }
      if (place.y > 45000.) { trim = vec3f(0.13,0.26,0.48); }
      if (place.y > 0. && place.y < 30000.) { trim = vec3f(0.11,0.31,0.19); }
      if (place.y < -20000.) { trim = vec3f(0.74,0.35,0.05); }
      if (place.x > 50000.) { trim = vec3f(0.48,0.12,0.13); }
      albedo = vec3f(0.79,0.77,0.68);
      if (in.wall.w == -44.) { albedo = trim; }
      if (in.wall.w == -46.) {
        let screen = band(p.y,1.35,0.33,wide)*band(p.x,in.wall.x*0.5,0.4,wide);
        let stripe = band(p.y,0.45,0.2,wide);
        albedo = mix(albedo,trim,stripe);
        albedo = mix(albedo,vec3f(0.036,0.078,0.08),screen);
        let meter = band(p.y,1.42,0.09,wide)*band(p.x,in.wall.x*0.5,0.24,wide);
        let hose = band(abs(p.x-in.wall.x*0.5),0.46,0.05,wide)*band(p.y,0.91,0.57,wide)
                 + band(length(vec2f(p.x-in.wall.x*0.5,p.y-0.34)),0.46,0.05,wide)*step(p.y,0.34);
        let nozzle = band(p.y,1.18,0.22,wide)*band(p.x,in.wall.x*0.5+0.46,0.085,wide);
        albedo = mix(albedo,vec3f(0.52,0.77,0.71),meter);
        albedo = mix(albedo,vec3f(0.032,0.034,0.036),clamp(hose+nozzle,0.,1.));
      }
      if (in.wall.w == -43. && !roof) {
        let pane = band(p.y,1.85,1.3,wide)*band(fract(p.x/2.),0.5,0.44,wide*0.5);
        let door = band(p.x,in.wall.x*0.5,0.85,wide)*band(p.y,1.3,1.3,wide);
        albedo = mix(albedo,vec3f(0.045,0.09,0.11),pane);
        albedo = mix(albedo,trim,door);
        let glass_door = band(p.x,in.wall.x*0.5,0.69,wide)*band(p.y,1.62,0.76,wide);
        albedo = mix(albedo,vec3f(0.08,0.14,0.16),glass_door);
        albedo += 0.6*band(p.y,1.15,0.04,wide)*band(p.x,in.wall.x*0.5,0.52,wide);
      }
      color = albedo*(sky_light(n)+sun*max(dot(n,frame.sun.xyz),0.));
    }
    if (in.wall.w == -42.) {
      let door = band(p.x,8.5,0.68,wide)*band(p.y,1.15,1.15,wide);
      let slot = band(p.y,1.85,0.4,wide)*band(abs(p.x-8.5),4.,2.3,wide);
      let handle = band(p.x,8.1,0.05,wide)*band(p.y,1.1,0.18,wide);
      color = mix(color,vec3f(0.055,0.09,0.105)+vec3f(0.8,0.48,0.18)*evening(),slot);
      color = mix(color,vec3f(0.27,0.12,0.045)+handle*0.7,door);
    }
    if (in.wall.w == -41.) {
      let mullion = band(fract(p.x/2.125),0.5,0.47,wide/2.);
      let panes = mullion*band(p.y,1.5,1.44,wide);
      let sofa = band(p.x,9.,2.,wide)*band(p.y,0.48,0.43,wide);
      let shade = band(p.x,6.,0.42,wide)*band(p.y,1.65,0.28,wide);
      let stand = band(p.x,6.,0.04,wide)*band(p.y,0.69,0.69,wide);
      let room = mix(vec3f(0.23,0.13,0.066),vec3f(0.58,0.47,0.31),sofa+stand)+shade;
      let reflection = sky_mirror(reflect(v,n),0.08)*0.12;
      let light = room*(sky_light(n)*0.65+vec3f(1.5,0.83,0.35)*evening());
      color = mix(color,light+reflection,panes);
    }
  }
  let o = outlook(place);
  color += albedo * headlamps(in.p);
  color = misty(color, in.p, place, in.p.y + frame.eye.y, o, sun, in.sun.w);
  return vec4f(through_air(color, in.p), 1.0);
}
