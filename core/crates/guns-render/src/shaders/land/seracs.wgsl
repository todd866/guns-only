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

const APART = 6.5;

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
  if (ice < 0.7) { return nowhere; }
  let lie = textureSampleLevel(near_land, blended, uv, 0.0);
  let climb = undone(lie.xy);
  // The same sums as north.wgsl, so that the blades stand where the ground is cracked.
  let wide_patch = textureSampleLevel(strokes, repeats, place / 1900.0 + vec2f(0.37, 0.11), 0.0).rg;
  let patchy = textureSampleLevel(strokes, repeats, vec2f(place.x * 0.83 + place.y * 0.56, place.y * 0.83 - place.x * 0.56) / 420.0, 0.0).rg;
  let broken = smoothstep(0.36, 0.60, wide_patch.g * 0.7 + patchy.g * 0.3 + clamp(length(climb), 0.0, 0.4));
  if (chance(h >> 5u) > broken * 1.4 - 0.10) { return nowhere; }

  let r = chance(mixed(cell, 803u));
  let tall = (2.2 + 6.0 * r * r) * (0.35 + 0.65 * broken) * grown;
  let long = 7.0 + 6.0 * chance(h >> 9u);
  let thick = 2.8 + 2.4 * chance(h >> 7u);
  // They stand across the flow, more or less together.
  let turn = 0.6 + (wide_patch.r - 0.5) * 2.6 + (chance(h >> 11u) - 0.5) * 0.9;
  let ahead = vec2f(sin(turn), cos(turn));
  let across = vec2f(ahead.y, -ahead.x);
  // A broken ridge with two peaks and a gap between, whose sides are nearly upright and which leans over itself.
  let low = 0.25 + 0.45 * chance(h >> 13u);
  let other = 0.45 + 0.55 * chance(h >> 17u);
  let gap = (chance(h >> 19u) - 0.5) * 0.8;
  var points = array(
    vec3f(-1.0, 0.0, -1.0), vec3f(1.0, 0.0, -1.0), vec3f(-1.0, 0.0, 1.0), vec3f(1.0, 0.0, 1.0),
    vec3f(-0.75, 1.0, 0.25), vec3f(gap, low, -0.3), vec3f(0.7, other, 0.2));
  var order = array(0u, 4u, 5u, 0u, 5u, 1u, 1u, 5u, 6u, 2u, 5u, 4u, 2u, 3u, 5u, 3u, 6u, 5u, 0u, 2u, 4u, 1u, 6u, 3u);
  let foot = ground_height(place) - frame.eye.y;
  let lean = (chance(h >> 15u) - 0.3) * 0.35 * tall;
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
  var c = mix(vec3f(0.150, 0.420, 0.620), vec3f(0.520, 0.690, 0.790), smoothstep(0.05, 0.75, up * 0.8 + (layer.r - 0.5) * 0.5));
  c = mix(c, vec3f(0.700, 0.760, 0.790), smoothstep(0.45, 0.95, n.y) * 0.7);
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
