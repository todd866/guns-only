// The snow on the nearest roofs, as deep as it is: see land/roofs.rs. The roof under it, and every one farther off, is painted
// white by buildings.wgsl, whose measures of a house these are.

@group(1) @binding(14) var<uniform> squares: array<vec4f, 1024>;

const HOUSE = 0u; const BLOCK = 1u; const BARN = 5u; const TRAILER = 7u; const SHOP_BOARDED = 49u;
// Lines along the roof and from one side of it to the other, less one. Keep in step with roofs.rs.
const ALONG = 11u; const ACROSS = 12u;

struct V {
  @builtin(position) clip: vec4f,
  @location(0) p: vec3f,
  @location(1) n: vec3f,
  // Along and across the roof, metres.
  @location(2) at: vec2f,
  // Sunlight that reaches it, and w the share the hills let past.
  @location(3) @interpolate(flat) sun: vec4f,
}

// The roof: half its length and half its width with what hangs over the walls, the height of its ridge and its slope. Then how
// deep the snow is, and two numbers of its own.
struct Roof { half: vec2f, ridge: f32, slope: f32, deep: f32, own: vec2f }

// Snow ends in a round edge. How much of it is left this far in from there.
fn rounded(inside: f32, wide: f32) -> f32 {
  let k = 1. - clamp(inside / wide, 0., 1.);
  return sqrt(max(1. - k * k, 0.));
}

fn blanket(p: vec2f, r: Roof) -> vec3f {
  let inside = max(r.half - abs(p), vec2f(0.));
  // It wanders slowly, so that no two houses side by side have the same.
  let wander = 1. + 0.17 * sin(0.83 * p.x + 6.3 * r.own.x) + 0.12 * sin(0.47 * p.x - 1.35 * p.y + 9.1 * r.own.y);
  let deep = r.deep * wander * mix(0.80, 1., smoothstep(0., 1.6, abs(p.y)));
  let y = r.ridge - r.slope * sqrt(p.y * p.y + 0.09) + deep * rounded(inside.x, 0.36) * rounded(inside.y, 0.42);
  // It creeps out past the eaves and hangs there.
  let sag = (1. - smoothstep(vec2f(0.), vec2f(0.36, 0.42), inside)) * min(1., 2.5 * r.deep);
  return vec3f(p.x + sign(p.x) * 0.05 * sag.x, y - 0.07 * sag.y, p.y + sign(p.y) * 0.10 * sag.y);
}

fn line(k: u32, last: u32, half: f32) -> f32 {
  var from_edge = array(0., 0.045, 0.16, 0.42);
  let narrow = min(1., half / 1.4);
  if (k < 4u) { return from_edge[k] * narrow - half; }
  if (k > last - 4u) { return half - from_edge[last - k] * narrow; }
  let reach = half - 0.42 * narrow;
  return mix(-reach, reach, f32(k - 3u) / f32(last - 6u));
}

@vertex fn vs(@builtin(vertex_index) i: u32, @location(0) at: vec4f, @location(1) size: vec2u, @location(2) kind: vec2u, @location(3) square: u32, @location(4) left: f32) -> V {
  let split_house = kind.y >= 64u && kind.y < 192u;
  let is_garage = kind.y >= 128u && kind.y < 192u;
  let h = mixed(vec2i(i32(round(at.x * 32767.0)), i32(round(at.z * 32767.0))), 700u);
  var a = chance(h);
  var b = chance(mixed(vec2i(i32(h & 0xffffu), 3), 701u));
  if (split_house) {
    let ph = mixed(vec2i(i32(kind.y & 31u), 19), 703u);
    a = chance(ph);
    b = chance(mixed(vec2i(i32(ph & 0xffffu), 3), 701u));
  }
  let turn = at.w * 3.14159265;
  let s = sin(turn); let c = cos(turn);
  let place = at.xyz * 32767.0 / 16.0 + squares[square & 1023u].xyz;
  let half = vec2f(size) / 32.0;
  var tall = f32(kind.x) * 0.5;
  if (is_garage) { tall -= 0.35 * fract(a * 5.0); }
  var rise = half.y * 0.09;
  let bkind = select(kind.y, HOUSE, split_house);
  switch (bkind) {
    case HOUSE: {
      rise = min(half.y * (0.55 + 0.35 * b), tall * 0.45);
      if (is_garage) {
        rise = min(min(half.y * (0.45 + 0.25 * b), tall * 0.42), max(tall - 2.48, 0.35));
      }
    }
    case BARN: { rise = min(half.y * 0.75, tall * 0.5); }
    case TRAILER: { rise = 0.35; }
    case BLOCK, SHOP_BOARDED: { rise = 0.0; }
    default: {}
  }
  let flat_shop = bkind == BLOCK || bkind == SHOP_BOARDED;
  let over = select(select(0.0, 0.14, flat_shop), 0.45, bkind == HOUSE || bkind == BARN);
  // Trim the garage snow overhang to 0 on the end that meets the main house wall.
  let over_neg = select(over, 0.0, kind.y >= 128u && kind.y < 160u);
  let over_pos = select(over, 0.0, kind.y >= 160u && kind.y < 192u);
  let half_x = half.x + 0.5 * (over_neg + over_pos);
  let shift_x = 0.5 * (over_pos - over_neg);
  let roof = Roof(vec2f(half_x, half.y + over), tall, rise / max(half.y, 0.1), mix(0.34, 0.54, fract(a * 13.)) * left * land.look.w, vec2f(a, b));
  let cell = i / 6u;
  var corners = array(vec2u(0u, 0u), vec2u(0u, 1u), vec2u(1u, 1u), vec2u(0u, 0u), vec2u(1u, 1u), vec2u(1u, 0u));
  let k = vec2u(cell % ALONG, cell / ALONG) + corners[i % 6u];
  let on = vec2f(line(k.x, ALONG, roof.half.x), line(k.y, ACROSS, roof.half.y));
  var q = blanket(on, roof);
  let e = 0.03;
  let x = blanket(on + vec2f(e, 0.), roof) - blanket(on - vec2f(e, 0.), roof);
  let z = blanket(on + vec2f(0., e), roof) - blanket(on - vec2f(0., e), roof);
  var n = normalize(cross(z, x));
  n *= select(-1., 1., n.y >= 0.);
  q.x += shift_x;
  var p = place + vec3f(q.x * s - q.z * c, q.y, q.x * c + q.z * s);
  let height = p.y + frame.eye.y;
  p.y -= fallen(p.xz);
  let lit = past_hills(outlook(place_of(p)), height + 2.0);
  return V(frame.view_proj * vec4f(p, 1.0), p, vec3f(n.x * s - n.z * c, n.y, n.x * c + n.z * s), on, vec4f(open_sun_light(p) * lit, lit));
}

@fragment fn fs(in: V) -> @location(0) vec4f {
  let wide = max(max(length(dpdx(in.p)), length(dpdy(in.p))), 0.01);
  let place = place_of(in.p);
  // The wind's soft folds, and a crust that catches the light close by.
  let fold = textureSampleLevel(strokes, repeats, in.at / vec2f(15., 9.) + place / 640., log2(max(wide * 57., 1.))).rg - 0.5;
  let crust = (textureSampleLevel(strokes, repeats, in.at / 1.7, log2(max(wide * 480., 1.))).rg - 0.5) * (1. - smoothstep(0.01, 0.07, wide));
  let n = normalize(normalize(in.n) + vec3f(fold.r, 0., fold.g) * 0.34 + vec3f(crust.r, 0., crust.g) * 0.16);
  let albedo = SNOW * (0.90 + 0.06 * fold.r);
  let sun = in.sun.rgb * jet_shadow(in.p);
  // Under the hanging edge there is less sky.
  let open = 0.72 + 0.28 * smoothstep(-0.2, 0.5, in.n.y);
  var color = albedo * (sun * max(dot(n, frame.sun.xyz), 0.0) + sky_light(n) * open);
  color += albedo * headlamps(in.p);
  color = misty(color, in.p, place, in.p.y + frame.eye.y, outlook(place), sun, in.sun.w);
  return vec4f(through_air(color, in.p), 1.0);
}
