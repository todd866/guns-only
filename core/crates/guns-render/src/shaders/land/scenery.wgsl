// Trees and buildings: whole models, never cut out with transparency, so that a tiled graphics card
// can throw away what is hidden before shading it.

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
const METAL = 6u;
const GLASS = 7u;

// Where each square of trees and group of buildings lies from the eye.
@group(1) @binding(12) var<uniform> origins: array<vec4f, 1024>;

// Keep in step with plants.rs, and BAND with crowd.rs.
const DENSE = 0.3;
const BAND = 0.15;

@vertex fn vs(
  @location(0) corner: vec3f, @location(1) normal: vec4f, @location(2) color: vec4f,
  @location(3) at: vec4f, @location(4) turn: vec2f, @location(5) tint: vec4f,
  @location(6) tall: f32, @location(7) origin: u32,
) -> V {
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
  let height = foot.y + frame.eye.y + corner.y * size;
  foot.y -= fallen(foot.xz);
  let turned = vec3f(corner.x * turn.y + corner.z * turn.x, corner.y, corner.z * turn.y - corner.x * turn.x);
  let n = vec3f(normal.x * turn.y + normal.z * turn.x, normal.y, normal.z * turn.y - normal.x * turn.x);
  var p = foot + turned * size;
  let made_of = u32(normal.w * 127.0 + 0.5);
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
    let open = in.color.a * mix(0.7, 1.0, clump.r);
    // Light that comes through leaves from behind is warmer than what they send back.
    let behind = max(-dot(n, frame.sun.xyz), 0.0) * 0.30 * mix(0.4, 1.0, in.color.a);
    color = shown(albedo, n, v, sun * mix(0.25, 1.0, open), 0.45, open) + albedo * vec3f(1.25, 1.05, 0.55) * sun * behind;
  } else {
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
