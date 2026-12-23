// Blades of broken ice, standing where a glacier bends, close to the eye. Like the grass there is no list of
// them: each corner works out from its number which blade it belongs to, and whether there is one.

struct V {
  @builtin(position) clip: vec4f,
  @location(0) p: vec3f,
  // Height above the foot, 0..1 of a tall blade; along it, metres; and a number of its own.
  @location(1) at: vec3f,
  @location(2) n: vec3f,
  @location(3) @interpolate(flat) dirty: f32,
}

const APART = BLADES_APART;

@vertex fn vs(@builtin(vertex_index) vi: u32, @builtin(instance_index) i: u32) -> V {
  let nowhere = V(vec4f(0.0, 0.0, -1.0, 1.0), vec3f(0.0), vec3f(0.0), vec3f(0.0), 0.0);
  let side = u32(land.look.z);
  let cell = vec2i(floor(frame.eye.xz / APART)) + vec2i(i32(i % side), i32(i / side)) - i32(side / 2u);
  let h = mixed(cell, 801u);
  let place = (vec2f(cell) + 0.15 + 0.7 * vec2f(chance(h), chance(mixed(cell, 802u)))) * APART;
  let at = place - frame.eye.xz;
  let reach = 0.5 * f32(side) * APART;
  let grown = smoothstep(1.0, 0.7, length(at) / reach + 0.2 * chance(h >> 3u) - 0.1);
  if (grown <= 0.0 || dot(vec3f(at.x, -land.grass_cell.w, at.y), frame.forward.xyz) < -20.0) { return nowhere; }
  let uv = place / (2.0 * NEAR_HALF) + 0.5;
  let ice = textureSampleLevel(kinds, blended, uv, 0.0).r;
  let lie = textureSampleLevel(near_land, blended, uv, 0.0);
  let climb = undone(lie.xy);
  // The same sums as north.wgsl, so that the blades stand where the ground is cracked.
  let wide_patch = textureSampleLevel(strokes, repeats, place / 1900.0 + vec2f(0.37, 0.11), 0.0).rg;
  let patchy = textureSampleLevel(strokes, repeats, vec2f(place.x * 0.83 + place.y * 0.56, place.y * 0.83 - place.x * 0.56) / 420.0, 0.0).rg;
  let broken = smoothstep(0.30, 0.56, wide_patch.g * 0.7 + patchy.g * 0.3 + clamp(length(climb), 0.0, 0.4)) * smoothstep(1100.0, 800.0, frame.eye.y - land.grass_cell.w);
  let edge = textureSampleLevel(near_cover, blended, uv, 1.0).b;
  if (ice < mix(0.70, 0.30, min(edge * 8.0, 1.0)) || edge > 0.75) { return nowhere; }
  if (chance(h >> 5u) > broken * 1.4 - 0.10 + edge * 5.0) { return nowhere; }

  let r = chance(mixed(cell, 803u));
  // The front stands in the water as a wall.
  let front = smoothstep(0.04, 0.25, textureSampleLevel(near_cover, blended, uv, 1.0).b);
  let tall = (4.0 + 9.5 * r * r + 8.0 * front) * (0.35 + 0.65 * broken) * grown;
  let long = 9.0 + 8.0 * chance(h >> 9u);
  let thick = 5.0 + 2.4 * chance(h >> 7u);
  // They stand across the flow, more or less together.
  let down = normalize(place - ICE_FROM);
  let turn = atan2(-down.y, down.x) + (wide_patch.r - 0.5) * 0.9 + (chance(h >> 11u) - 0.5) * 0.5;
  let ahead = vec2f(sin(turn), cos(turn));
  let across = vec2f(ahead.y, -ahead.x);
  // A block with a shoulder, worn round, whose back rises to two unequal crests.
  let low = 0.35 + 0.60 * chance(h >> 13u);
  let other = 0.60 + 0.40 * chance(h >> 17u);
  let slip = (chance(h >> 19u) - 0.5) * 0.5;
  var points = array(
    vec3f(-1.0, 0.0, -1.0), vec3f(1.0, 0.0, -1.0), vec3f(1.0, 0.0, 1.0), vec3f(-1.0, 0.0, 1.0),
    vec3f(-0.84, 0.66 * low, -0.58), vec3f(0.66, 0.72 * other, -0.40), vec3f(0.86, 0.60 * other, 0.62), vec3f(-0.62, 0.78 * low, 0.36),
    vec3f(-0.66 + slip * 0.6, low, slip * 0.7), vec3f(0.52 + slip * 0.6, other, -slip * 0.8));
  var order = array(
    0u, 4u, 5u, 0u, 5u, 1u, 1u, 5u, 6u, 1u, 6u, 2u, 2u, 6u, 7u, 2u, 7u, 3u, 3u, 7u, 4u, 3u, 4u, 0u,
    4u, 8u, 9u, 4u, 9u, 5u, 5u, 9u, 6u, 6u, 9u, 8u, 6u, 8u, 7u, 7u, 8u, 4u);
  let foot = ground_height(place) - frame.eye.y;
  let lean = (chance(h >> 15u) - 0.3) * 0.30 * tall;
  var corner: array<vec3f, 3>;
  let face = vi / 3u;
  for (var k = 0u; k < 3u; k++) {
    let q = points[order[face * 3u + k]];
    let sunk = select(0.0, -1.5, q.y == 0.0);
    let flat = ahead * q.x * long * 0.5 + across * (q.z * thick * 0.5 + q.y * lean);
    corner[k] = vec3f(at.x + flat.x, foot + q.y * tall + sunk + dot(climb, flat), at.y + flat.y);
  }
  let q = points[order[vi]];
  let p = corner[vi % 3u];
  var n = normalize(cross(corner[1] - corner[0], corner[2] - corner[0]));
  // Outward, whichever way round the corners go.
  let middle = vec3f(at.x, foot + 0.3 * tall, at.y);
  if (dot(n, (corner[0] + corner[1] + corner[2]) / 3.0 - middle) < 0.0) { n = -n; }
  // Worn a little round.
  n = normalize(n + 0.35 * normalize(vec3f(p.x - at.x, (p.y - foot - 0.25 * tall) * 1.5, p.z - at.y)));
  return V(frame.view_proj * vec4f(p, 1.0), p, vec3f(q.y * tall / 8.0, q.x * long, chance(h >> 2u)), n, 1.0 - smoothstep(0.20, 0.60, lie.a));
}

@fragment fn fs(in: V) -> @location(0) vec4f {
  let place = place_of(in.p);
  let height = in.p.y + frame.eye.y;
  let wide = max(length(dpdx(in.p)), length(dpdy(in.p)));
  // Layers of old winters lie across a blade, and meltwater has fluted it from the top down.
  let layer = textureSampleLevel(strokes, repeats, vec2f(in.at.y / 40.0 + in.at.z, height / 9.0), log2(max(wide * 40.0, 1.0))).rg;
  let flute = textureSampleLevel(tops, repeats, vec2f((place.x + place.y) / 21.0, height / 60.0), log2(max(wide * 24.0, 1.0)));
  let n = normalize(in.n + vec3f(flute.b - 0.5, 0.0, flute.a - 0.5) * 0.8);
  let up = clamp(in.at.x * 2.2, 0.0, 1.0);
  // Blue where the ice is clean and the light has come through it, white where the sun has rotted the top.
  var c = mix(vec3f(0.085, 0.340, 0.560), vec3f(0.430, 0.640, 0.760), smoothstep(0.05, 0.95, up * 0.8 + (layer.r - 0.5) * 0.5));
  c = mix(c, vec3f(0.700, 0.760, 0.790), smoothstep(0.55, 1.0, n.y) * 0.6);
  c = mix(c, vec3f(0.185, 0.180, 0.175), smoothstep(0.55, 0.80, layer.g + in.dirty * 0.45) * mix(0.35, 0.85, in.dirty));
  c = snowed(c, n.y, 0.9);
  let sun = open_sun_light(in.p) * past_hills(outlook(place), height) * jet_shadow(in.p);
  let facing = max(dot(n, frame.sun.xyz), 0.0);
  // Some of the light on the far side comes out on this one, blue.
  let through = max(-dot(n, frame.sun.xyz), 0.0) * 0.30 + 0.06;
  let open = mix(0.35, 1.0, up);
  var color = c * (sun * facing + sky_light(n) * open) + vec3f(0.10, 0.34, 0.52) * sun * through * mix(0.5, 1.0, up);
  let o = outlook(place);
  color = misty(color, in.p, place, height, o, sun, 1.0);
  return vec4f(through_air(color, in.p), 1.0);
}
