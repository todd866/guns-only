// Tufts of grass on open ground close to the eye. There is no list of them: each corner works out
// which tuft it belongs to from its number.

const BLADES = 5u;

struct V {
  @builtin(position) clip: vec4f,
  @location(0) p: vec3f,
  @location(1) color: vec3f,
}

// Height of the ground on the triangle that is drawn there.
fn ground_height(place: vec2f) -> f32 {
  let q = (place + NEAR_HALF) / 30.0;
  let c = vec2i(floor(q));
  let f = fract(q);
  let h = vec2f(f32(textureLoad(near_heights, c + vec2i(1, 0), 0).r), f32(textureLoad(near_heights, c + vec2i(0, 1), 0).r));
  if (f.x + f.y <= 1.0) {
    let a = f32(textureLoad(near_heights, c, 0).r);
    return (a + dot(h - a, f)) * HEIGHT_STEP;
  }
  let e = f32(textureLoad(near_heights, c + vec2i(1, 1), 0).r);
  return (e + dot(h.yx - e, 1.0 - f)) * HEIGHT_STEP;
}

@vertex fn vs(@builtin(vertex_index) vi: u32, @builtin(instance_index) i: u32) -> V {
  let nowhere = V(vec4f(0.0, 0.0, -1.0, 1.0), vec3f(0.0), vec3f(0.0));
  let side = u32(land.grass.w);
  let offset = vec2i(i32(i % side), i32(i / side));
  let cell = vec2i(land.grass_cell.xy) + offset;
  let h = mixed(cell, 501u);
  let at = land.grass.xy + (vec2f(offset) + vec2f(chance(h), chance(mixed(cell, 502u)))) * land.grass.z;
  let place = at + frame.eye.xz;
  let away = length(vec3f(at.x, land.grass_cell.w, at.y));
  // Tufts shrink into the ground toward the end of their range, each at its own distance.
  let reach = 0.5 * land.grass.w * land.grass.z;
  let grown = smoothstep(1.0, 0.75, length(at - (land.grass.xy + reach)) / reach + 0.3 * chance(h >> 3u) - 0.15);
  if (grown <= 0.0 || dot(vec3f(at.x, -land.grass_cell.w, at.y), frame.forward.xyz) < -2.0) { return nowhere; }
  let uv = place / (2.0 * NEAR_HALF) + 0.5;
  let cover = textureSampleLevel(near_cover, blended, uv, 0.0);
  let runway_at = on_runway(vec3f(at.x, 0.0, at.y));
  let mown = runway_at.x > -70.0 && runway_at.x < 300.0 && runway_at.y > -100.0 && runway_at.y < 2900.0;
  let lot = parcel(place);
  if (cover.r > 0.42 || cover.b > 0.25 || cover.a > 0.4 || mown || (has_lane(lot.border) && lot.away < 2.2)) { return nowhere; }

  let lie = textureSampleLevel(near_land, blended, uv, 0.0);
  let kind = chance(mixed(cell, 503u));
  // Mostly low tussocks, some tall dry stems.
  let tall = (0.35 + 0.45 * kind + 0.9 * step(0.90, kind)) * grown;
  let blade = f32(vi / 3u);
  let turn = blade * 2.513 + kind * 6.283;
  let out = vec2f(cos(turn), sin(turn));
  let wide = 0.16 + 0.10 * kind;
  var q = vec3f(0.0);
  switch (vi % 3u) {
    case 0u: { q = vec3f(out.x * 0.10 - out.y * wide, -0.05, out.y * 0.10 + out.x * wide); }
    case 1u: { q = vec3f(out.x * 0.10 + out.y * wide, -0.05, out.y * 0.10 - out.x * wide); }
    default: { q = vec3f(out.x * tall * 0.7, tall, out.y * tall * 0.7); }
  }
  let ground = ground_height(place);
  let p = vec3f(at.x, ground - frame.eye.y, at.y) + q;
  let tip = select(0.0, 1.0, vi % 3u == 2u);
  let color = field_color(lie.b, lie.a) * mix(vec3f(0.80, 0.95, 0.70), vec3f(1.35, 1.2, 0.95), chance(h >> 7u)) * mix(0.55, 1.15, tip);
  let climb = undone(lie.xy);
  let n = normalize(vec3f(-climb.x, 1.0, -climb.y) + vec3f(out.x, 0.0, out.y) * 0.35);
  let sun = sun_light(p) * past_hills(outlook(place), ground);
  return V(frame.view_proj * vec4f(p, 1.0), p, shown(color, n, normalize(p), sun, 0.55, mix(0.6, 1.0, tip)));
}

@fragment fn fs(in: V) -> @location(0) vec4f { return vec4f(through_air(in.color, in.p), 1.0); }
