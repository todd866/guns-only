// Automotive instrument faces for textured vehicle cabs: speedometer, tachometer, fuel,
// coolant temperature, manual gear/4WD indicator, and AM/FM stereo readout.
// Rendered into the six-region SCREENS atlas (see guns_models::SCREENS) when seated in a cab.

struct CabDials {
  // x: speed mph, y: rpm (0..5000), z: fuel (0..1), w: coolant temp (0..1)
  gauges: vec4f,
  // x: active gear (0=R, 1..5=forward), y: 4wd mode (0=2HI, 1=4HI, 2=4LO), z: indicator (-1 left, 0 off, +1 right), w: backlight (0 day .. 1 night/tunnel)
  state: vec4f,
  // x: odometer miles, y: radio freq * 10 (e.g. 985.0 = 98.5 FM), z: blink phase (0..1), w: reserved
  extra: vec4f,
}

@group(0) @binding(0) var<uniform> cab: CabDials;

struct Out {
  @builtin(position) clip: vec4f,
  @location(0) uv: vec2f,
}

@vertex fn vs(@builtin(vertex_index) i: u32) -> Out {
  let x = f32(i & 1u) * 2.0;
  let y = f32(i >> 1u) * 2.0;
  return Out(vec4f(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0), vec2f(x, y));
}

// Crisp anti-aliased 7-segment digit cluster centered at p = (0, 0).
fn cab_digits(p: vec2f, value: f32, places: u32, aa: f32, pad: bool) -> f32 {
  let cell = p.x + 0.5 * f32(places);
  if (cell < 0.0 || cell >= f32(places) || abs(p.y) > 0.88) { return 0.0; }
  let power = places - 1u - u32(cell);
  let scales = array<u32, 6>(1u, 10u, 100u, 1000u, 10000u, 100000u);
  let tens = scales[min(power, 5u)];
  let n = u32(round(max(value, 0.0)));
  if (!pad && power > 0u && n < tens) { return 0.0; }
  let segs = array<u32, 10>(63u, 6u, 91u, 79u, 102u, 109u, 125u, 7u, 127u, 111u);
  let mask = segs[(n / tens) % 10u];
  let x = fract(cell) - 0.5;
  let y = abs(p.y);
  let hor = select(select(1u, 8u, p.y > 0.0), 64u, y < 0.34);
  let side = select(select(32u, 16u, p.y > 0.0), select(2u, 4u, p.y > 0.0), x > 0.0);
  let h = max(abs(x) - 0.28, min(y, abs(y - 0.68)) - 0.088);
  let v = max(abs(abs(x) - 0.31) - 0.088, abs(y - 0.34) - 0.29);
  let d = min(select(1.0, h, (mask & hor) != 0u), select(1.0, v, (mask & side) != 0u));
  let a = clamp(aa, 0.012, 0.14);
  return 1.0 - smoothstep(-a, a, d);
}

// 5x7 crisp bitmap letters for automotive dial legends (top-to-bottom rows).
const CH_M = vec2u(0x8eeb5u, 0x4631u);
const CH_P = vec2u(0xf463eu, 0x4210u);
const CH_H = vec2u(0x8c63fu, 0x4631u);
const CH_R = vec2u(0xf463eu, 0x5251u);
const CH_F = vec2u(0xfc21eu, 0x4210u);
const CH_U = vec2u(0x8c631u, 0x462eu);
const CH_E = vec2u(0xfc21eu, 0x421fu);
const CH_L = vec2u(0x84210u, 0x421fu);
const CH_T = vec2u(0xf9084u, 0x1084u);
const CH_C = vec2u(0x74610u, 0x422eu);
const CH_N = vec2u(0x8e6b5u, 0x4e31u);
const CH_O = vec2u(0x74631u, 0x462eu);
const CH_I = vec2u(0x71084u, 0x108eu);
const CH_S = vec2u(0x7c20eu, 0x043eu);
const CH_X = vec2u(0x8c544u, 0x2a31u);
const CH_2 = vec2u(0x74422u, 0x221fu);
const CH_4 = vec2u(0x11951u, 0x7c42u);

fn glyph_bit(cell: vec2i, g: vec2u) -> f32 {
  if (any(cell < vec2i(0)) || cell.x >= 5 || cell.y >= 7) { return 0.0; }
  let bit = select(19, 34, cell.y >= 4) - cell.y * 5 - cell.x;
  return f32((select(g.x, g.y, cell.y >= 4) >> u32(bit)) & 1u);
}

fn glyph(p: vec2f, g: vec2u) -> f32 {
  let q = p + vec2f(2.0, 3.0);
  if (any(q < vec2f(-1.0)) || q.x >= 5.0 || q.y >= 7.0) { return 0.0; }
  let cell = vec2i(floor(q));
  let f = smoothstep(vec2f(0.14), vec2f(0.86), fract(q));
  return mix(
    mix(glyph_bit(cell, g), glyph_bit(cell + vec2i(1, 0), g), f.x),
    mix(glyph_bit(cell + vec2i(0, 1), g), glyph_bit(cell + vec2i(1, 1), g), f.x),
    f.y,
  );
}

fn word3(p: vec2f, a: vec2u, b: vec2u, c: vec2u) -> f32 {
  return max(glyph(p + vec2f(6.0, 0.0), a), max(glyph(p, b), glyph(p - vec2f(6.0, 0.0), c)));
}

fn word4(p: vec2f, a: vec2u, b: vec2u, c: vec2u, d: vec2u) -> f32 {
  return max(
    max(glyph(p + vec2f(9.0, 0.0), a), glyph(p + vec2f(3.0, 0.0), b)),
    max(glyph(p - vec2f(3.0, 0.0), c), glyph(p - vec2f(9.0, 0.0), d)),
  );
}

fn dial_palette() -> mat3x3f {
  // Warm incandescent backlighting at dusk/night/tunnel; crisp dark slate + ivory ink by day.
  let night = saturate(cab.state.w);
  let face = mix(vec3f(0.022, 0.025, 0.029), vec3f(0.014, 0.016, 0.018), night);
  let ink = mix(vec3f(0.86, 0.84, 0.78), vec3f(1.00, 0.76, 0.36), night);
  let red = mix(vec3f(0.88, 0.14, 0.07), vec3f(1.00, 0.22, 0.08), night);
  return mat3x3f(face, ink, red);
}

fn dial_bg(p: vec2f, pal: mat3x3f, aa: f32) -> vec3f {
  let r = length(p);
  let ring = 1.0 - smoothstep(0.008 - aa, 0.008 + aa, abs(r - 0.76));
  let subtle = mix(pal[0] * 0.85, pal[0] * 1.18, smoothstep(0.95, 0.15, r));
  return mix(subtle, pal[1] * 0.14, ring);
}

// Common circular automotive dial arc: -125 deg (0.0) to +125 deg (1.0), 0 deg at 12 o'clock (-Y).
const ARC_HALF: f32 = 2.1816616; // 125 degrees

fn dial_ticks(p: vec2f, major_count: u32, minor_per: u32, red_from: f32, aa: f32, pal: mat3x3f) -> vec4f {
  let r = length(p);
  if (r < 0.66 || r > 0.96) { return vec4f(0.0); }
  let ang = atan2(p.x, -p.y + 1e-6);
  if (abs(ang) > ARC_HALF + 0.06) { return vec4f(0.0); }
  let total = f32(major_count * minor_per);
  let step_a = (2.0 * ARC_HALF) / total;
  let frac = (ang + ARC_HALF) / (2.0 * ARC_HALF);
  let idx = clamp(round(frac * total), 0.0, total);
  let tick_a = -ARC_HALF + idx * step_a;
  let d_ang = abs(ang - tick_a) * r;
  let is_major = (u32(idx) % minor_per) == 0u;
  let is_half = !is_major && (minor_per >= 4u) && ((u32(idx) % (minor_per / 2u)) == 0u);
  let r0 = select(select(0.84, 0.80, is_half), 0.73, is_major);
  let r1 = 0.94;
  let hw = select(select(0.0085, 0.011, is_half), 0.0175, is_major);
  let m = (1.0 - smoothstep(hw - aa, hw + aa, d_ang))
        * smoothstep(r0 - aa, r0 + aa, r)
        * (1.0 - smoothstep(r1 - aa, r1 + aa, r));
  let is_red = (idx / f32(minor_per)) >= red_from;
  let col = select(pal[1], pal[2], is_red);
  return vec4f(col, m);
}

fn speedometer(uv: vec2f, aa: f32) -> vec3f {
  let p = uv * 2.0 - 1.0;
  let pal = dial_palette();
  var c = dial_bg(p, pal, aa);
  let t = dial_ticks(p, 6u, 4u, 99.0, aa, pal);
  c = mix(c, t.rgb, t.a);

  // Numerals 0, 20, 40, 60, 80, 100, 120 along inner radius 0.56.
  for (var k = 0u; k <= 6u; k++) {
    let a = -ARC_HALF + (2.0 * ARC_HALF) * f32(k) / 6.0;
    let center = vec2f(sin(a), -cos(a)) * 0.55;
    let val = f32(k * 20u);
    let places = select(select(1u, 2u, k >= 1u), 3u, k >= 5u);
    let sz = select(0.092, 0.076, k >= 5u);
    let ink = cab_digits((p - center) / sz, val, places, aa / sz, false);
    c = mix(c, pal[1], ink);
  }

  // "MPH" legend above odometer.
  c = mix(c, pal[1] * 0.85, word3((p - vec2f(0.0, 0.27)) / 0.017, CH_M, CH_P, CH_H));

  // Recessed 6-digit mechanical odometer box.
  let box_d = max(abs(p.x) - 0.34, abs(p.y - 0.46) - 0.11);
  if (box_d < 0.025) {
    let border = 1.0 - smoothstep(-aa, aa, abs(box_d) - 0.012);
    let inside = 1.0 - smoothstep(-aa, aa, box_d);
    c = mix(c, vec3f(0.008, 0.009, 0.011), inside);
    c = mix(c, pal[1] * 0.28, border);
    let odo = cab_digits((p - vec2f(0.0, 0.46)) / 0.092, cab.extra.x, 6u, aa / 0.092, true);
    c = mix(c, pal[1] * 0.94, odo);
  }

  // Green turn-signal indicator arrows at upper left / upper right.
  let blink = step(0.45, cab.extra.z);
  for (var s = -1; s <= 1; s += 2) {
    let on = blink * step(0.5, f32(s) * cab.state.z);
    let q = p - vec2f(f32(s) * 0.26, -0.24);
    let sx = q.x * f32(s);
    let tri = max(abs(q.y) - (0.075 - sx * 0.65), -sx - 0.04);
    let arrow = 1.0 - smoothstep(-aa, aa, tri);
    let led = mix(vec3f(0.015, 0.045, 0.020), vec3f(0.12, 0.96, 0.32), on);
    c = mix(c, led, arrow);
  }
  return c;
}

fn tachometer(uv: vec2f, aa: f32) -> vec3f {
  let p = uv * 2.0 - 1.0;
  let pal = dial_palette();
  var c = dial_bg(p, pal, aa);

  // Redline warning arc from 4.2 to 5.0 (4200..5000 RPM).
  let r = length(p);
  let ang = atan2(p.x, -p.y + 1e-6);
  let red_a0 = -ARC_HALF + (2.0 * ARC_HALF) * (4.2 / 5.0);
  if (ang > red_a0 && ang < ARC_HALF && r > 0.75 && r < 0.92) {
    let band = smoothstep(0.75, 0.77, r) * (1.0 - smoothstep(0.90, 0.92, r));
    c = mix(c, pal[2] * 0.65, band * 0.75);
  }

  let t = dial_ticks(p, 5u, 4u, 4.2, aa, pal);
  c = mix(c, t.rgb, t.a);

  for (var k = 0u; k <= 5u; k++) {
    let a = -ARC_HALF + (2.0 * ARC_HALF) * f32(k) / 5.0;
    let center = vec2f(sin(a), -cos(a)) * 0.55;
    let ink = cab_digits((p - center) / 0.115, f32(k), 1u, aa / 0.115, false);
    let col = select(pal[1], pal[2], k >= 5u);
    c = mix(c, col, ink);
  }

  c = mix(c, pal[1] * 0.85, word3((p - vec2f(0.0, 0.34)) / 0.019, CH_R, CH_P, CH_M));
  c = mix(c, pal[1] * 0.65, glyph((p - vec2f(-0.18, 0.52)) / 0.014, CH_X));
  c = mix(c, pal[1] * 0.65, cab_digits((p - vec2f(0.08, 0.52)) / 0.068, 1000.0, 4u, aa / 0.068, false));
  return c;
}

fn fuel_gauge(uv: vec2f, aa: f32) -> vec3f {
  let p = uv * 2.0 - 1.0;
  let pal = dial_palette();
  var c = dial_bg(p, pal, aa);

  // Reserve red band near E (0..0.18).
  let r = length(p);
  let ang = atan2(p.x, -p.y + 1e-6);
  let res_a1 = -ARC_HALF + (2.0 * ARC_HALF) * 0.18;
  if (ang > -ARC_HALF && ang < res_a1 && r > 0.74 && r < 0.92) {
    c = mix(c, pal[2] * 0.7, 0.7);
  }

  let t = dial_ticks(p, 4u, 2u, 99.0, aa, pal);
  c = mix(c, t.rgb, t.a);

  // E (lower-left), F (lower-right), FUEL (lower center).
  let e_pos = vec2f(sin(-ARC_HALF * 0.92), -cos(-ARC_HALF * 0.92)) * 0.52;
  let f_pos = vec2f(sin(ARC_HALF * 0.92), -cos(ARC_HALF * 0.92)) * 0.52;
  c = mix(c, pal[2], glyph((p - e_pos) / 0.032, CH_E));
  c = mix(c, pal[1], glyph((p - f_pos) / 0.032, CH_F));
  c = mix(c, pal[1] * 0.85, word4((p - vec2f(0.0, 0.42)) / 0.021, CH_F, CH_U, CH_E, CH_L));
  return c;
}

fn temp_gauge(uv: vec2f, aa: f32) -> vec3f {
  let p = uv * 2.0 - 1.0;
  let pal = dial_palette();
  var c = dial_bg(p, pal, aa);

  let r = length(p);
  let ang = atan2(p.x, -p.y + 1e-6);
  let cold_a = -ARC_HALF + (2.0 * ARC_HALF) * 0.20;
  let hot_a = -ARC_HALF + (2.0 * ARC_HALF) * 0.82;
  if (r > 0.74 && r < 0.92) {
    if (ang > -ARC_HALF && ang < cold_a) {
      c = mix(c, vec3f(0.14, 0.48, 0.92), 0.75);
    } else if (ang > hot_a && ang < ARC_HALF) {
      c = mix(c, pal[2] * 0.75, 0.75);
    }
  }

  let t = dial_ticks(p, 4u, 2u, 3.2, aa, pal);
  c = mix(c, t.rgb, t.a);

  let c_pos = vec2f(sin(-ARC_HALF * 0.92), -cos(-ARC_HALF * 0.92)) * 0.52;
  let h_pos = vec2f(sin(ARC_HALF * 0.92), -cos(ARC_HALF * 0.92)) * 0.52;
  c = mix(c, vec3f(0.28, 0.64, 0.98), glyph((p - c_pos) / 0.032, CH_C));
  c = mix(c, pal[2], glyph((p - h_pos) / 0.032, CH_H));
  c = mix(c, pal[1] * 0.85, word4((p - vec2f(0.0, 0.42)) / 0.021, CH_T, CH_E, CH_M, CH_P));
  return c;
}

// 5-speed manual gear & 4WD transfer-case window: "1 2 3 4 5 R" + "4HI" / "2HI".
fn gear_window(uv: vec2f, aa: f32) -> vec3f {
  let p = uv * 2.0 - 1.0;
  var c = vec3f(0.012, 0.015, 0.014);
  let gear_now = u32(round(clamp(cab.state.x, 0.0, 5.0))); // 0 = R, 1..5 = gears 1..5
  let amber = vec3f(1.0, 0.68, 0.18);
  let dim = vec3f(0.24, 0.17, 0.08);

  // Subtle recessed border.
  let frame_d = abs(max(abs(p.x) - 0.92, abs(p.y) - 0.86));
  c = mix(c, vec3f(0.05, 0.06, 0.06), 1.0 - smoothstep(-aa, aa, frame_d - 0.03));

  // Six gear slots across upper row: 1, 2, 3, 4, 5, R.
  for (var i = 0u; i < 6u; i++) {
    let gx = -0.72 + f32(i) * 0.288;
    let slot_gear = select(i + 1u, 0u, i == 5u);
    let is_on = slot_gear == gear_now;
    let q = p - vec2f(gx, -0.22);
    if (is_on) {
      let bx = abs(max(abs(q.x) - 0.115, abs(q.y) - 0.28));
      c = mix(c, amber, 1.0 - smoothstep(-aa, aa, bx - 0.025));
    }
    let ink = select(
      cab_digits(q / vec2f(0.16, 0.26), f32(i + 1u), 1u, aa * 4.0, false),
      glyph(q / vec2f(0.028, 0.055), CH_R),
      i == 5u,
    );
    c = mix(c, select(dim, amber, is_on), ink);
  }

  // Transfer-case readout below: 4HI or 2HI.
  let four = cab.state.y >= 0.5;
  let sub = word3((p - vec2f(0.0, 0.48)) / vec2f(0.024, 0.048), select(CH_2, CH_4, four), CH_H, CH_I);
  c = mix(c, vec3f(0.55, 0.82, 0.62), sub);
  return c;
}

// 1990s AM/FM stereo VFD display: frequency readout + STEREO.
fn radio_window(uv: vec2f, aa: f32) -> vec3f {
  let p = uv * 2.0 - 1.0;
  var c = vec3f(0.009, 0.016, 0.014);
  let teal = vec3f(0.18, 0.88, 0.58);
  let freq10 = max(cab.extra.y, 881.0);
  let whole = floor(freq10 * 0.1);
  let tenth = floor(freq10 - whole * 10.0);

  // Frequency digits (e.g. 98.5) + "FM".
  let d1 = cab_digits((p - vec2f(-0.34, -0.14)) / vec2f(0.20, 0.36), whole, 3u, aa * 3.5, false);
  let dot_d = length((p - vec2f(-0.01, 0.10)) / vec2f(0.045, 0.08));
  let dot_m = 1.0 - smoothstep(0.7, 1.1, dot_d);
  let d2 = cab_digits((p - vec2f(0.14, -0.14)) / vec2f(0.20, 0.36), tenth, 1u, aa * 3.5, false);
  let fm = max(
    glyph((p - vec2f(0.48, -0.12)) / vec2f(0.032, 0.064), CH_F),
    glyph((p - vec2f(0.68, -0.12)) / vec2f(0.032, 0.064), CH_M),
  );
  c = mix(c, teal, max(max(d1, d2), max(dot_m, fm)));

  // Lower subtle "STEREO" indicator bar.
  let bar = 1.0 - smoothstep(-aa, aa, max(abs(p.x) - 0.52, abs(p.y - 0.52) - 0.04));
  c = mix(c, teal * 0.45, bar);
  return c;
}

@fragment fn fs(in: Out) -> @location(0) vec4f {
  let u = in.uv.x;
  let v = in.uv.y;
  var col = vec3f(0.01);
  if (u < 0.5 && v < 0.5) {
    // screen_main: Speedometer (0..120 MPH)
    col = speedometer(vec2f(u * 2.0, v * 2.0), 0.005);
  } else if (u >= 0.5 && v < 0.5) {
    // screen_left: Tachometer (0..5000 RPM)
    col = tachometer(vec2f((u - 0.5) * 2.0, v * 2.0), 0.005);
  } else if (u < 0.5 && v >= 0.5) {
    // screen_right: Fuel gauge
    col = fuel_gauge(vec2f(u * 2.0, (v - 0.5) * 2.0), 0.007);
  } else if (u < 0.75 && v < 0.75) {
    // screen_lower: Coolant temperature
    col = temp_gauge(vec2f((u - 0.5) * 4.0, (v - 0.5) * 4.0), 0.010);
  } else if (u < 0.75 && v >= 0.75 && v < 0.9375) {
    // screen_upfront_l: Manual gear (1 2 3 4 5 R) + 4HI
    col = gear_window(vec2f((u - 0.5) * 4.0, (v - 0.75) / 0.1875), 0.012);
  } else if (u >= 0.75 && v >= 0.75 && v < 0.9375) {
    // screen_upfront_r: AM/FM stereo readout
    col = radio_window(vec2f((u - 0.75) * 4.0, (v - 0.75) / 0.1875), 0.012);
  }
  return vec4f(col, 1.0);
}
