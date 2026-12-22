// Trees and buildings: whole models, not cut out with transparency, so that a tiled graphics card can throw
// away what is hidden before shading it. Only the few trees closest to the eye are, by fs_near.

struct V {
  @builtin(position) clip: vec4f,
  @location(0) p: vec3f,
  @location(1) n: vec3f,
  // w is openness to the sky.
  @location(2) color: vec4f,
  // Sunlight that reaches it, and w the share the hills let past.
  @location(3) sun: vec4f,
  @location(4) @interpolate(flat) made_of: u32,
  // How far a tree has changed from one model to the next, 0..1.
  @location(5) @interpolate(flat) changed: f32,
}

const LEAVES = 0u;
// Keep in step with crowd.rs.
const LEAFY = 95.0;
const METAL = 6u;
const GLASS = 7u;
// Keep in step with company.rs. Canvas and flags store how many metres they give where others store openness.
const WOOL = 2u;
const CLOTH = 8u;
const FLYING = 9u;
const TURNING = 10u;
const HUB = 14.5;

// Where each square of trees and group of buildings lies from the eye.
@group(1) @binding(12) var<uniform> origins: array<vec4f, 1024>;

// Keep in step with plants.rs, and BAND with crowd.rs.
const DENSE = 0.3;
const BAND = 0.15;

@vertex fn vs(
  @location(0) corner_: vec3f, @location(1) normal_: vec4f, @location(2) color_: vec4f,
  @location(3) at: vec4f, @location(4) turn: vec2f, @location(5) tint: vec4f,
  @location(6) tall: f32, @location(7) origin: u32,
) -> V {
  var corner = corner_;
  var normal = normal_;
  var color = color_;
  var made_of = u32(normal.w * 127.0 + 0.5);
  if (made_of >= CLOTH) {
    let time = frame.sun.w;
    if (made_of == TURNING) {
      // Once round in fifty seconds.
      let s = sin(time * 0.126);
      let c = cos(time * 0.126);
      let y = corner.y - HUB;
      corner = vec3f(corner.x, HUB + y * c - corner.z * s, y * s + corner.z * c);
      normal = vec4f(normal.x, normal.y * c - normal.z * s, normal.y * s + normal.z * c, normal.w);
    } else {
      // A light wind, and then the noise of two jets. Both sides of a sheet go the same way.
      let noise = land.rotor.w;
      let side = select(-1.0, 1.0, dot(normal.xyz, vec3f(1.0, 0.9, 0.7)) > 0.0);
      let phase = dot(corner, vec3f(0.6, 0.5, 0.8));
      let calm = select(0.05, 0.45, made_of == FLYING);
      let slow = time * 2.6 - phase;
      let fast = time * 21.0 - phase * 1.7;
      let wave = calm * sin(slow) + noise * (0.5 * sin(fast) + 0.3 * sin(fast * 1.63 + 1.0) - 0.35);
      let slope = calm * cos(slow) + noise * (0.8 * cos(fast) + 0.5 * cos(fast * 1.63 + 1.0));
      // A flag is in strips that face a little apart, and must not come apart.
      let out = select(normal.xyz * side, vec3f(1.0, 0.0, 0.0), made_of == FLYING);
      corner += out * (wave * color.a);
      normal = vec4f(normalize(normal.xyz + vec3f(0.6, 0.5, 0.8) * (side * slope * color.a * 0.7)), normal.w);
      color.a = 0.92;
    }
    made_of = WOOL;
  }
  var foot = at.xyz + origins[origin].xyz;
  var size = at.w;
  // How far off it is still drawn, in 120ths of the greatest distance; 127 is always, and 128 more
  // marks part of a wood.
  let away = length(foot);
  let ends = select(land.trees.z, land.trees.y, away <= land.trees.y);
  let changed = saturate((away / ends - 1.0 + BAND) / BAND);
  let code = u32(tint.a * 255.0 + 0.5);
  if (code != 127u) {
    let far = f32(code & 127u) / 120.0;
    let share = away * land.trees.x;
    // A wood thins out with distance while its trees grow wider and their tops keep their height.
    let wider = select(1.0, 1.0 + 0.95 * saturate((share - DENSE) / (1.0 - DENSE)), code > 127u);
    // Each tree sinks into the ground over the last tenth of its range.
    let grown = saturate((far - share) / (0.1 * far));
    if (grown <= 0.0) { return V(vec4f(0.0, 0.0, -1.0, 1.0), vec3f(0.0), vec3f(0.0), vec4f(0.0), vec4f(0.0), 0u, 0.0); }
    foot.y -= tall * ((wider - 1.0) * 0.9 + wider * (1.0 - grown));
    size *= wider;
  }
  // Bare in winter: see `gold` in plants.rs.
  if (land.look.w > 0.0 && made_of == LEAVES && max(tint.r, max(tint.g, tint.b)) < 0.01) { return V(vec4f(0.0, 0.0, -1.0, 1.0), vec3f(0.0), vec3f(0.0), vec4f(0.0), vec4f(0.0), 0u, 0.0); }
  let height = foot.y + frame.eye.y + corner.y * size;
  foot.y -= fallen(foot.xz);
  let turned = vec3f(corner.x * turn.y + corner.z * turn.x, corner.y, corner.z * turn.y - corner.x * turn.x);
  let n = vec3f(normal.x * turn.y + normal.z * turn.x, normal.y, normal.z * turn.y - normal.x * turn.x);
  var p = foot + turned * size;
  // Branches sway in a rotor's wash.
  let push = blown(p.xz) * select(0.0, saturate(corner.y * 0.12), made_of == LEAVES);
  p += vec3f(push.x, 0.0, push.y) * (0.45 + 0.35 * sin(frame.sun.w * 11.0 + corner.x * 3.0 + corner.y * 2.0 + corner.z * 4.0));
  if (land.trees.w > 1.0 && away < 700.0 && code != 127u) {
    // The top of a tree goes farthest, and its leaves shake.
    let share = corner.y * size / max(tall, 0.5);
    let push = washed(foot.xz) * share * share * min(tall, 14.0) * 0.16;
    p += vec3f(push.x, 0.0, push.y) * (1.0 + 0.5 * sin(frame.sun.w * 31.0 + corner.x * 9.0 + corner.z * 7.0));
  }
  var own = color.rgb * color.rgb;
  // Leaves store only how light each one is; the tree brings the colour.
  if (made_of == LEAVES) { own = own.r * 4.0 * tint.rgb * tint.rgb; }
  let lit = past_hills(outlook(place_of(foot)), height);
  return V(frame.view_proj * vec4f(p, 1.0), p, n, vec4f(own, color.a), vec4f(open_sun_light(p) * lit, lit), made_of, changed);
}

fn seen(in: V) -> vec4f {
  let v = normalize(in.p);
  let sun = in.sun.rgb * jet_shadow(in.p);
  var n = normalize(in.n);
  let place = place_of(in.p);
  let height = in.p.y + frame.eye.y;
  var albedo = in.color.rgb;
  var color = vec3f(0.0);
  if (in.made_of == LEAVES) {
    // Clumps and sprays of leaves, finer than the model has. They are laid on from whichever side the
    // surface faces most, so that they never stretch.
    let side = abs(n);
    var uv = in.p.xz + frame.eye.xz;
    if (side.x > side.y && side.x >= side.z) { uv = vec2f(place.y, height); }
    else if (side.z > side.y) { uv = vec2f(place.x, height); }
    let dx = dpdx(in.p);
    let dy = dpdy(in.p);
    let wide = max(length(dx), length(dy));
    let clump = textureSampleLevel(tops, repeats, uv / 58.0, log2(max(wide * 8.8, 1.0)));
    let spray = textureSampleLevel(tops, repeats, uv.yx / 17.0 + 0.4, log2(max(wide * 30.0, 1.0)));
    let near = smoothstep(0.45, 0.08, wide);
    let lean = (clump.ba - 0.5) * 1.5 + (spray.ba - 0.5) * 1.2 * near;
    n = normalize(n + vec3f(lean.x, lean.y, lean.y - lean.x) * 0.75);
    // Between the clumps one sees into the dark of the crown.
    let depth = mix(0.38, 1.18, clump.r) * mix(1.0, mix(0.55, 1.25, spray.r), near);
    albedo *= depth * mix(vec3f(0.90, 1.02, 0.86), vec3f(1.10, 0.98, 1.05), clump.g);
    // Snow sits on top of the boughs, in clumps.
    albedo = snowed(albedo, normalize(in.n).y + (clump.r - 0.5) * 0.9 + (spray.r - 0.5) * 0.7 * near - 0.22, 0.62);
    let open = in.color.a * mix(0.7, 1.0, clump.r);
    // Light that comes through leaves from behind is warmer than what they send back.
    let behind = max(-dot(n, frame.sun.xyz), 0.0) * 0.30 * mix(0.4, 1.0, in.color.a);
    color = shown(albedo, n, v, sun * mix(0.25, 1.0, open), 0.45, open) + albedo * vec3f(1.25, 1.05, 0.55) * sun * behind;
  } else {
    albedo = snowed(albedo, n.y, 0.9);
    color = shown(albedo, n, v, sun * mix(0.6, 1.0, in.color.a), 0.0, in.color.a);
    if (in.made_of >= METAL) {
      if (dot(n, v) > 0.0) { n = -n; }
      let sharp = select(0.45, 0.08, in.made_of == GLASS);
      let glancing = select(0.25, 0.04, in.made_of == GLASS) + 0.6 * pow(1.0 - max(-dot(n, v), 0.0), 5.0);
      let h = max(dot(n, normalize(frame.sun.xyz - v)), 0.0);
      color += sky_mirror(reflect(v, n), sharp) * glancing * in.color.a + sun * pow(h, 2.0 / (sharp * sharp)) * glancing;
    }
  }
  let o = outlook(place);
  color = misty(color, in.p, place, height, o, sun, in.sun.w);
  return vec4f(through_air(color, in.p), 1.0);
}

@fragment fn fs(in: V) -> @location(0) vec4f { return seen(in); }

// A leaf in each square of a grid, a long oval lying any way round. Below 1 is inside it. The second number is
// the leaf's own, 0..1.
fn leaf(uv: vec2f, salt: i32) -> vec2f {
  let cell = floor(uv);
  let own = hashed(vec3i(vec2i(cell), salt));
  let off = uv - cell - 0.5 - (vec2f(f32(own & 255u), f32((own >> 8u) & 255u)) / 255.0 - 0.5) * 0.24;
  let turn = f32((own >> 16u) & 255u) / 255.0 * 6.2832;
  let along = vec2f(cos(turn), sin(turn));
  let across = dot(off, vec2f(-along.y, along.x)) / 0.27;
  return vec2f(length(vec2f(dot(off, along) / 0.52, across)), f32(own >> 24u) / 255.0);
}

fn hashed(v: vec3i) -> u32 {
  var h = (u32(v.x) * 0x9E3779B1u) ^ (u32(v.y) * 0x85EBCA77u) ^ (u32(v.z) * 0xC2B2AE3Du);
  h = (h ^ (h >> 15u)) * 0x2C1B3C6Du;
  h = (h ^ (h >> 12u)) * 0x297A2D39u;
  return h ^ (h >> 15u);
}

// How much of a pixel the leaves of one size cover, and which leaf it is. `size` is in leaves to a metre, and
// `wide` the metres in a pixel.
fn leaves(uv: vec2f, size: f32, wide: f32, room: f32) -> vec3f {
  let low = leaf(uv * size, 1);
  let high = leaf(uv.yx * size * 1.15 + 0.37, 2);
  let nearest = select(low, high, high.x < low.x);
  // One pixel's step across the leaf, so that its edge is smooth.
  let edge = max(wide * size / 0.27, 0.001);
  return vec3f(saturate((room - nearest.x) / edge + 0.5), nearest);
}

// Close to, the models' sprays of leaves are flat shards a metre long. Leaves are cut out of them here, so that
// their outlines break up. With distance the leaves double in size, again and again, so that one is never as small
// as a pixel; then they fill in. Right in front of the eye they thin out, where they would only be in the way.
@fragment fn fs_near(in: V) -> Some {
  let away = length(in.p);
  let wide = max(length(dpdx(in.p)), length(dpdy(in.p)));
  let place = vec3f(place_of(in.p).x, in.p.y + frame.eye.y, place_of(in.p).y);
  let side = abs(normalize(in.n));
  var uv = place.xz;
  if (side.x > side.y && side.x >= side.z) { uv = place.zy; } else if (side.z > side.y) { uv = place.xy; }
  let coarse = clamp(log2(wide / 0.016), 0.0, 2.0);
  let filled = smoothstep(LEAFY * 0.75, LEAFY * 0.98, away);
  let room = mix(0.25, 1.0, smoothstep(3.0, 11.0, away)) + 3.0 * filled;
  let size = 4.6 * exp2(-floor(coarse));
  let fine = leaves(uv, size, wide, room);
  let next = leaves(uv, size * 0.5, wide, room);
  let made = mix(fine, next, fract(coarse));
  let color = seen(in);
  if (in.made_of != LEAVES) { return Some(color, 15u); }
  // As many of the pixel's four samples as the leaves cover.
  let mask = u32(made.x * 4.0 + 0.5);
  if (mask == 0u) { discard; }
  // Each leaf has its own shade, and curls from the rib down to its edge.
  let shade = (0.74 + 0.52 * made.z) * (1.12 - 0.30 * min(made.y, 1.0));
  return Some(vec4f(color.rgb * mix(shade, 1.0, filled), color.a), (1u << mask) - 1u);
}

// Set for the simpler of the two models a changing tree is drawn with.
override COMING: bool = false;

struct Some {
  @location(0) color: vec4f,
  @builtin(sample_mask) mask: u32,
}

// Part of a pixel's samples, in a pattern that differs from pixel to pixel. The other model takes
// exactly the rest, so that the two together leave no holes.
@fragment fn fs_changing(in: V) -> Some {
  let start = fract(52.9829189 * fract(dot(in.clip.xy, vec2f(0.06711056, 0.00583715))));
  var mask = 0u;
  for (var i = 0u; i < 4u; i++) {
    let comes = fract(start + f32(i) * 0.25) < in.changed;
    if (comes == COMING) { mask |= 1u << i; }
  }
  if (mask == 0u) { discard; }
  return Some(seen(in), mask);
}
