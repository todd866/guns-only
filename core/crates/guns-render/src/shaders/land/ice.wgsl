// The foot of the Knik glacier close to the eye, and what has fallen off it into the lake: one sheet over the ground in
// squares that double in size with distance, lifted and split where the ice is broken. Far off it lies down on the
// ground, which north.wgsl paints with the same cracks.

struct V {
  @builtin(position) clip: vec4f,
  @location(0) p: vec3f,
  @location(1) n: vec3f,
  // Metres over the foot; how deep in a crack, 0..1; how much of the wall over the water it is, 0..1; and 1 for ice afloat.
  @location(2) at: vec4f,
}

const FINEST = 1.7;
const LEVELS = 5u;

fn noise(uv: vec2f, metres: f32, size: f32) -> vec2f {
  return textureSampleLevel(strokes, repeats, uv, log2(max(size / metres * 512.0, 1.0))).rg;
}

struct Body { up: f32, deep: f32, wall: f32, afloat: f32 }

// How far the ice stands over the ground at a place. `size` is metres between corners, so that nothing finer is asked for.
fn body(place: vec2f, size: f32) -> Body {
  let uv = place / (2.0 * NEAR_HALF) + 0.5;
  // The survey takes meltwater and rubble on it for holes.
  let share = max(textureSampleLevel(kinds, blended, uv, 0.0).r, smoothstep(0.62, 0.80, textureSampleLevel(kinds, blended, uv, 3.0).r));
  let about = textureSampleLevel(kinds, blended, uv, 4.0).r;
  let water = textureSampleLevel(near_cover, blended, uv, 0.0).b;
  let lake = textureSampleLevel(near_cover, blended, uv, 3.0).b;
  let q = on_ice(place);
  let ragged = noise(place / 170.0, 170.0, size);
  let coarse = noise(place / 640.0 + 0.3, 640.0, size);
  if (share + (ragged.r - 0.5) * 0.35 < 0.42) {
    if (water < 0.55 || about < 0.02) { return Body(-3.0 - 0.4 * size, 0.0, 0.0, 0.0); }
    // Afloat: lumps of every size, thick by the face and thinning out.
    let thick = smoothstep(0.02, 0.42, about + (coarse.r - 0.5) * 0.25);
    let a = noise(place / 118.0, 118.0, size);
    let b = noise(place.yx / 43.0 + 0.4, 43.0, size);
    let crowd = thick * (0.6 + 0.8 * ragged.g);
    let large = (a.r - 0.81 + 0.18 * crowd) * (18.0 + 30.0 * b.g);
    let small = (b.r - 0.785 + 0.21 * crowd) * 11.0;
    // Broken, not worn: the tops are cut off at a slant.
    let up = min(max(large, small), 0.8 + 5.0 * a.g * thick + (b.g - 0.5) * 3.0) - 0.2;
    return Body(max(up, -2.0), 0.0, 0.0, 1.0);
  }
  // Most broken by the water; far up it the cracks close.
  let near_water = smoothstep(0.0, 0.30, lake);
  let broken = saturate(smoothstep(0.42, 0.62, coarse.g + 0.45 * near_water) + near_water * 0.8) * smoothstep(41000.0, 38000.0, place.x) * step(29000.0, place.x) * step(-1000.0, place.y);
  if (broken <= 0.0) { return Body(-3.0 - 0.4 * size, 0.0, 0.0, 0.0); }
  // Long cracks across the flow, one behind another; then others at a slant that cut the slabs into blocks.
  let first = noise(vec2f(q.x / 330.0, q.y / 1500.0), 330.0, size);
  let second = noise(vec2f((q.x + 0.6 * q.y) / 260.0, (q.y - 0.5 * q.x) / 610.0) + 0.37, 260.0, size);
  let gape = 0.016 + 0.030 * broken * coarse.r;
  let lines = abs(fract(first.r * 2.6 + 0.2) - 0.5) / 2.6;
  let one = smoothstep(gape * 0.25, gape * 1.3, lines);
  let two = mix(1.0, smoothstep(gape * 0.2, gape * 1.2, abs(fract(second.r * 2.1) - 0.5) / 2.1), smoothstep(0.35, 0.8, broken));
  let whole = min(one, two);
  // Blocks lean on one another at all heights, and here and there one has gone.
  let slab = floor(first.r * 2.6 + 0.7) * 1.7 + floor(second.r * 2.1 + 0.5) * 2.9;
  let lean = (first.g - 0.5) * 16.0 + (second.g - 0.5) * 12.0 + (fract(slab * 0.618 + first.g * 0.4) - 0.5) * 7.0;
  let sharp = noise(q / vec2f(61.0, 97.0) + 0.2, 61.0, size);
  let jag = (0.35 - abs(sharp.r - 0.5) * 2.2) * 5.5 + (sharp.g - 0.5) * 3.0;
  let face = smoothstep(0.02, 0.22, lake) * smoothstep(0.90, 0.42, share + 0.25 * ragged.g);
  let crown = 9.5 * broken + lean * broken * broken + jag * broken + (17.0 + 12.0 * coarse.r) * face;
  return Body(max(crown, 3.5 * broken + 0.4) * mix(0.10, 1.0, whole) * smoothstep(0.0, 0.25, broken), (1.0 - whole) * broken, face, 0.0);
}

@vertex fn vs(@builtin(vertex_index) vi: u32, @builtin(instance_index) i: u32) -> V {
  let nowhere = V(vec4f(0.0, 0.0, -1.0, 1.0), vec3f(0.0), vec3f(0.0), vec4f(0.0));
  let side = u32(land.look.z);
  let level = i / (side * side);
  let k = i % (side * side);
  let size = FINEST * f32(1u << level);
  let half = f32(side) * 0.5;
  // Each level is laid out from corners of the next, so that nothing slides as the eye moves.
  let middle = floor(frame.eye.xz / (2.0 * size)) * 2.0;
  let cell = vec2f(f32(k % side), f32(k / side)) - half;
  if (level > 0u && max(abs(cell.x + 0.5), abs(cell.y + 0.5)) < half * 0.5 - 2.0) { return nowhere; }
  let first = (middle + cell) * size;
  let centre = first + size * 0.5 - frame.eye.xz;
  if (dot(vec3f(centre.x, -land.grass_cell.w, centre.y), frame.forward.xyz) < -size * 2.0 - 30.0) { return nowhere; }
  let uv = (first + size * 0.5) / (2.0 * NEAR_HALF) + 0.5;
  if (textureSampleLevel(kinds, blended, uv, 4.0).r < 0.015) { return nowhere; }
  var corners = array(vec2f(0.0, 0.0), vec2f(0.0, 1.0), vec2f(1.0, 1.0), vec2f(0.0, 0.0), vec2f(1.0, 1.0), vec2f(1.0, 0.0));
  let place = first + corners[vi] * size;
  let at = place - frame.eye.xz;
  let here = body(place, size);
  let step_ = size * 0.8;
  let east = body(place + vec2f(step_, 0.0), size).up;
  let north = body(place + vec2f(0.0, step_), size).up;
  let reach = FINEST * f32(1u << (LEVELS - 1u)) * half;
  let grown = smoothstep(reach, reach * 0.65, length(at));
  let ground = ground_height(place) - frame.eye.y;
  // A coarser level lies a little under the finer one it meets.
  let up = select(here.up, here.up * grown - (1.0 - grown) * 2.0, here.up > 0.0) - 0.12 * f32(level);
  let p = vec3f(at.x, ground + up, at.y);
  let n = normalize(vec3f((here.up - east) / step_, 1.0, (here.up - north) / step_));
  return V(frame.view_proj * vec4f(p, 1.0), p, n, vec4f(here.up, here.deep, here.wall, here.afloat));
}

@fragment fn fs(in: V) -> @location(0) vec4f {
  let place = place_of(in.p);
  let height = in.p.y + frame.eye.y;
  let dx = dpdx(in.p);
  let dy = dpdy(in.p);
  let wide = max(length(dx), length(dy));
  var facet = normalize(cross(dx, dy));
  if (dot(facet, in.p) > 0.0) { facet = -facet; }
  // Neither round nor cut like a stone: broken edges, and rot and grit on the faces.
  let tall = 1.0 - abs(facet.y);
  let on_face = vec2f(place.x + place.y, height * 1.7);
  let wall_grain = textureSampleLevel(strokes, repeats, on_face / 37.0, log2(max(wide * 14.0, 1.0))).rg;
  let top_grain = textureSampleLevel(strokes, repeats, place / 29.0, log2(max(wide * 17.6, 1.0))).rg;
  let grain = mix(top_grain, wall_grain, smoothstep(0.25, 0.7, tall));
  let pits = textureSampleLevel(tops, repeats, mix(place, on_face, tall) / 13.0, log2(max(wide * 39.0, 1.0)));
  let n = normalize(mix(in.n, facet, 0.55) + vec3f(pits.b - 0.5, (grain.r - 0.5) * 0.4, pits.a - 0.5) * 0.7 * smoothstep(1.2, 0.2, wide));
  let q = on_ice(place);
  let old = textureSampleLevel(strokes, repeats, vec2f(q.y / 900.0, q.x / 2600.0), 1.0).g;
  // Old snow and rock flour: most of it is a dirty white.
  var c = mix(vec3f(0.64, 0.70, 0.735), vec3f(0.40, 0.435, 0.46), saturate(grain.g * 0.75 + (old - 0.5) * 1.1 - 0.02));
  c = mix(c, c * vec3f(0.62, 0.90, 1.04), smoothstep(0.3, 0.8, tall) * 0.75);
  // Grit gathers on what is nearly level.
  c = mix(c, vec3f(0.195, 0.188, 0.178), smoothstep(0.66, 0.84, top_grain.g + (old - 0.5) * 0.8) * smoothstep(0.5, 0.9, n.y) * 0.75);
  // Blue where the light has come a long way through: down in the cracks, and where a piece fell off lately.
  let fresh = smoothstep(0.57, 0.66, textureSampleLevel(strokes, repeats, on_face / 210.0 + 0.6, 0.0).g) * smoothstep(0.35, 0.7, tall);
  let blue = saturate(in.at.y * 1.2 + fresh * 0.8 + in.at.w * smoothstep(1.0, 0.0, in.at.x) * 0.5);
  c = mix(c, vec3f(0.095, 0.345, 0.520), blue * 0.85);
  // Where the lake has melted into it there is a dark line.
  let line = in.at.z * smoothstep(2.6, 0.8, in.at.x + (grain.r - 0.5) * 1.5) + in.at.w * smoothstep(0.35, 0.05, in.at.x);
  c = mix(c, vec3f(0.060, 0.130, 0.165), saturate(line) * 0.8);
  c = snowed(c, n.y, 0.9);
  let o = outlook(place);
  let sun = open_sun_light(in.p) * past_hills(o, height) * jet_shadow(in.p);
  let facing = max(dot(n, frame.sun.xyz), 0.0);
  let open = mix(1.0, 0.30, in.at.y) * mix(0.72, 1.0, n.y * 0.5 + 0.5);
  let through = max(-dot(n, frame.sun.xyz), 0.0) * 0.16 * (1.0 - in.at.y);
  var color = c * (sun * facing * mix(1.0, 0.45, in.at.y) + sky_light(n) * open) + vec3f(0.12, 0.30, 0.42) * sun * through;
  color = misty(color, in.p, place, height, o, sun, 1.0);
  return vec4f(through_air(color, in.p), 1.0);
}
