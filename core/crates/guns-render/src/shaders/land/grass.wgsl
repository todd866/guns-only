// Tufts of grass on open ground close to the eye. There is no list of them: each corner works out
// which tuft it belongs to from its number.

struct V {
  @builtin(position) clip: vec4f,
  @location(0) p: vec3f,
  @location(1) color: vec3f,
  // What the open sky alone would show.
  @location(2) shaded: vec3f,
}

@vertex fn vs(@builtin(vertex_index) vi: u32, @builtin(instance_index) i: u32) -> V {
  let nowhere = V(vec4f(0.0, 0.0, -1.0, 1.0), vec3f(0.0), vec3f(0.0), vec3f(0.0));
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
  let laid = textureSampleLevel(paint, blended, (at - land.paint.xy) * land.paint.z + 0.5, 0.0);
  if (laid.a > 0.3) { return nowhere; }
  let runway_at = on_runway(vec3f(at.x, 0.0, at.y));
  let old_fields = land.look.y == 0.0;
  let mown = old_fields && runway_at.x > -70.0 && runway_at.x < 300.0 && runway_at.y > -100.0 && runway_at.y < 2900.0;
  if (cover.r > 0.42 || cover.b > 0.25 || cover.a > 0.4 || mown) { return nowhere; }
  if (old_fields) {
    let lot = parcel(place);
    if (has_lane(lot.border) && lot.away < 2.2) { return nowhere; }
  }

  // A few dry stems stand out of the snow.
  if (chance(h >> 9u) < land.look.w * 0.93) { return nowhere; }

  let lie = textureSampleLevel(near_land, blended, uv, 0.0);
  let kind = chance(mixed(cell, 503u));
  // Mostly low tussocks, some tall dry stems.
  let tall = (0.28 + 0.34 * kind + 0.45 * step(0.93, kind)) * grown;
  let blade = f32(vi / 3u);
  let turn = blade * 2.399 + kind * 6.283;
  let out = vec2f(cos(turn), sin(turn));
  let wide = 0.055 + 0.04 * kind;
  var q = vec3f(0.0);
  switch (vi % 3u) {
    case 0u: { q = vec3f(out.x * 0.10 - out.y * wide, -0.05, out.y * 0.10 + out.x * wide); }
    case 1u: { q = vec3f(out.x * 0.10 + out.y * wide, -0.05, out.y * 0.10 - out.x * wide); }
    default: { q = vec3f(out.x * tall * 0.55, tall * (0.75 + 0.25 * cos(blade * 1.7)), out.y * tall * 0.55); }
  }
  if (vi % 3u == 2u) {
    // Grass lies down before a rotor's wash, and shivers.
    let push = blown(at);
    let hard = length(push);
    let shiver = sin(frame.sun.w * (19.0 + 9.0 * kind) + blade * 2.0 + dot(place, vec2f(1.7, 2.3))) * 0.22;
    q = vec3f(q.x + push.x * tall * (1.1 + shiver), q.y * (1.0 - 0.72 * hard * (1.0 + shiver)), q.z + push.y * tall * (1.1 + shiver));
  }
  if (vi % 3u == 2u && land.trees.w > 1.0) {
    let push = clamp(washed(at) * 1.6, vec2f(-1.0), vec2f(1.0)) * tall;
    q = vec3f(q.x + push.x, q.y * (1.0 - 0.55 * min(length(push) / tall, 1.0)), q.z + push.y);
  }
  let ground = ground_height(place);
  let p = vec3f(at.x, ground - frame.eye.y, at.y) + q;
  let tip = select(0.0, 1.0, vi % 3u == 2u);
  var color = field_color(lie.b, lie.a) * mix(vec3f(0.80, 0.92, 0.72), vec3f(1.12, 1.05, 0.92), chance(h >> 7u)) * mix(0.45, 0.80, tip);
  // In a northern summer it is all still green.
  if (land.look.y > 0.0) { color = mix(color, vec3f(0.115, 0.165, 0.055) * (0.75 + 0.5 * chance(h >> 7u)) * mix(0.45, 0.80, tip), 0.8 * (1.0 - land.season.y)); }
  let climb = undone(lie.xy);
  let n = normalize(vec3f(-climb.x, 1.0, -climb.y) + vec3f(out.x, 0.0, out.y) * 0.35);
  let sun = open_sun_light(p) * past_hills(outlook(place), ground);
  let open = mix(0.6, 1.0, tip);
  return V(frame.view_proj * vec4f(p, 1.0), p, shown(color, n, normalize(p), sun, 0.55, open), color * sky_light(n) * open);
}

@fragment fn fs(in: V) -> @location(0) vec4f {
  let shade = textureSampleLevel(paint, blended, (in.p.xz - land.paint.xy) * land.paint.z + 0.5, 0.0).r;
  let lit = (1.0 - shade) * jet_shadow(in.p);
  return vec4f(through_air(mix(in.shaded, in.color, lit), in.p), 1.0);
}
