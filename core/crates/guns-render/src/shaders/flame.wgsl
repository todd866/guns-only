// The afterburner flame: a soft glowing volume, stepped through along the line of sight inside a
// box that holds it. Goes after frame and light.

// Keep in step with FlameUniforms in jets/flame.rs. Flame axes: x and y across, z the way the
// exhaust goes, origin at the middle of the nozzle exit, metres.
struct Flame {
  clip: mat4x4f,
  world: mat3x4f,
  // The eye in flame axes, and seconds.
  eye: vec4f,
  // Half width and half height of the nozzle, length of the flame, strength 0..1.
  size: vec4f,
  // 1 for a rectangular nozzle, 0 for a round one; then an arbitrary number that differs per flame.
  shape: vec4f,
}
@group(1) @binding(0) var<storage, read> flames: array<Flame>;

override STEPS: i32 = 10;

struct Hull {
  @builtin(position) clip: vec4f,
  @location(0) q: vec3f,
  @location(1) p: vec3f,
  @location(2) @interpolate(flat) flame: u32,
}

// The box grows a little to the rear, as the flame does.
@vertex fn vs(@builtin(vertex_index) k: u32, @builtin(instance_index) i: u32) -> Hull {
  var faces = array<vec3u, 12>(
    vec3u(0, 2, 1), vec3u(1, 2, 3), vec3u(4, 5, 6), vec3u(5, 7, 6), vec3u(0, 1, 4), vec3u(1, 5, 4),
    vec3u(2, 6, 3), vec3u(3, 6, 7), vec3u(0, 4, 2), vec3u(2, 4, 6), vec3u(1, 3, 5), vec3u(3, 7, 5));
  let c = faces[k / 3u][k % 3u];
  let corner = vec3f(f32(c & 1u) * 2.0 - 1.0, f32((c >> 1u) & 1u) * 2.0 - 1.0, f32(c >> 2u));
  let size = flames[i].size;
  let q = corner * vec3f(size.x * 1.25, size.y * 1.6, size.z);
  var out: Hull;
  out.clip = flames[i].clip * vec4f(q, 1.0);
  out.q = q;
  out.p = vec4f(q, 1.0) * flames[i].world;
  out.flame = i;
  return out;
}

fn hash(x: f32) -> f32 { return fract(sin(x * 12.9898) * 43758.547); }

fn wobble(x: f32) -> f32 {
  let i = floor(x);
  let f = x - i;
  return mix(hash(i), hash(i + 1.0), f * f * (3.0 - 2.0 * f));
}

// Light given off per metre at a point in the flame.
fn glow(q: vec3f, size: vec4f, square: f32, time: f32) -> vec3f {
  let along = q.z / size.z;
  // Rectangular at the nozzle, round further back, and thinner as it burns out.
  let across = abs(q.xy) / size.xy;
  let boxy = mix(length(across), max(across.x, across.y), square * exp(-3.0 * along));
  let taper = mix(1.0, 0.45, along);
  let r = boxy / taper;
  // Shock cells: where the jet overshoots and is squeezed back it glows in a row of diamonds.
  let cell = size.y * 2.6;
  let phase = fract(q.z / cell + 0.35);
  let waist = 1.0 - abs(phase * 2.0 - 1.0);
  let diamond = smoothstep(0.0, 0.55, waist * 0.9 - r) * exp(-2.4 * along) * smoothstep(0.0, 0.5, q.z / cell);
  let ripple = 0.8 + 0.4 * wobble(q.z * 3.0 - time * 55.0);
  let body = smoothstep(1.0, 0.1, r) * exp(-2.8 * along) * (1.0 - along) * ripple;
  let shell = smoothstep(1.15, 0.8, r) * smoothstep(0.45, 0.95, r) * exp(-5.0 * along);
  return vec3f(1.0, 0.34, 0.13) * body * 1.1 + vec3f(1.0, 0.58, 0.30) * diamond * 3.6 + vec3f(0.42, 0.24, 0.62) * shell * 0.35;
}

@fragment fn fs(in: Hull) -> @location(0) vec4f {
  let flame = flames[in.flame];
  let size = flame.size;
  let ray = normalize(in.q - flame.eye.xyz);
  // From the front of the box, where this pixel is, to its back.
  let inv = 1.0 / (ray + vec3f(1e-5));
  let far = max((vec3f(-1.25 * size.x, -1.6 * size.y, 0.0) - in.q) * inv, (vec3f(1.25 * size.x, 1.6 * size.y, size.z) - in.q) * inv);
  let reach = max(min(far.x, min(far.y, far.z)), 0.0);
  let step = reach / f32(STEPS);
  // Starting each pixel's steps at a different place hides the steps.
  var t = step * fract(52.9829189 * fract(dot(in.clip.xy, vec2f(0.06711056, 0.00583715))));
  var light = vec3f(0.0);
  let time = flame.eye.w + flame.shape.y * 17.0;
  for (var i = 0; i < STEPS; i++) {
    light += glow(in.q + ray * t, size, flame.shape.x, time);
    t += step;
  }
  let flicker = 0.88 + 0.24 * wobble(time * 31.0);
  light *= step * size.w * flicker * 2.2;
  return vec4f(through_air(light, in.p) - through_air(vec3f(0.0), in.p), 0.0);
}
