// The afterburner flame: a soft glowing volume, stepped through along the line of sight inside a
// box that holds it. Goes after frame, light and near_air.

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

// The box, in half widths and half heights of the nozzle. Keep in step with ROOM in jets/flame.rs.
const ROOM = vec2f(1.3, 1.8);

fn hash(x: f32) -> f32 { return fract(sin(x * 12.9898) * 43758.547); }

fn wobble(x: f32) -> f32 {
  let i = floor(x);
  let f = x - i;
  return mix(hash(i), hash(i + 1.0), f * f * (3.0 - 2.0 * f));
}

struct Hull {
  @builtin(position) clip: vec4f,
  @location(0) q: vec3f,
  // What the air lets through, and the flicker, both already in one number for the whole flame.
  @location(1) @interpolate(flat) strength: vec3f,
  @location(2) @interpolate(flat) flame: u32,
}

@vertex fn vs(@builtin(vertex_index) k: u32, @builtin(instance_index) i: u32) -> Hull {
  var faces = array<vec3u, 12>(
    vec3u(0, 2, 1), vec3u(1, 2, 3), vec3u(4, 5, 6), vec3u(5, 7, 6), vec3u(0, 1, 4), vec3u(1, 5, 4),
    vec3u(2, 6, 3), vec3u(3, 6, 7), vec3u(0, 4, 2), vec3u(2, 4, 6), vec3u(1, 3, 5), vec3u(3, 7, 5));
  let c = faces[k / 3u][k % 3u];
  let corner = vec3f(f32(c & 1u) * 2.0 - 1.0, f32((c >> 1u) & 1u) * 2.0 - 1.0, f32(c >> 2u));
  let size = flames[i].size;
  let q = corner * vec3f(size.xy * ROOM, size.z);
  var out: Hull;
  out.clip = flames[i].clip * vec4f(q, 1.0);
  out.q = q;
  let middle = vec4f(0.0, 0.0, 0.3 * size.z, 1.0) * flames[i].world;
  let time = flames[i].eye.w + flames[i].shape.y * 17.0;
  out.strength = past_near_air(middle) * size.w * (0.88 + 0.24 * wobble(time * 31.0));
  out.flame = i;
  return out;
}

// Light given off per metre at a point in the flame.
fn glow(q: vec3f, size: vec4f, square: f32, time: f32) -> vec3f {
  let along = q.z / size.z;
  // Rectangular at the nozzle, but round within a metre or two, and thinner as it burns out.
  let even = sqrt(size.x * size.y);
  let across = abs(q.xy) / (mix(size.xy, vec2f(1.12 * even), smoothstep(0.0, 4.0 * even, q.z)) * mix(1.0, 0.55, along));
  let r = mix(length(across), max(across.x, across.y), square * exp(-1.5 * q.z));
  let fade = (1.0 - along) * (1.0 - along);
  let ripple = 0.92 + 0.16 * wobble(q.z * 1.6 - time * 40.0);

  // Shock cells: where the jet overshoots and is squeezed back it glows in a row of diamonds. Each
  // cell is a little shorter than the one before, and the turbulence around them soon wins.
  let n = q.z / (2.3 * even);
  let beat = fract(n * (1.0 + 0.05 * n) + 0.3);
  let waist = 1.0 - abs(beat * 2.0 - 1.0);
  let cells = smoothstep(-0.35, 0.75, waist - r) * exp(-5.0 * along) * fade;

  let core = smoothstep(0.75, 0.0, r) * exp(-3.2 * along) * fade * mix(0.45, 1.0, waist);
  let body = smoothstep(1.0, 0.15, r) * exp(-1.6 * along) * fade * ripple;
  let shell = smoothstep(1.2, 0.8, r) * smoothstep(0.3, 0.9, r) * exp(-3.5 * along) * fade;
  return vec3f(1.0, 0.27, 0.06) * body * 3.6 + vec3f(1.0, 0.40, 0.12) * core * 3.4
    + vec3f(1.0, 0.52, 0.22) * cells * 3.6 + vec3f(0.36, 0.22, 0.80) * shell * 0.8;
}

@fragment fn fs(in: Hull) -> @location(0) vec4f {
  let flame = flames[in.flame];
  let size = flame.size;
  let ray = normalize(in.q - flame.eye.xyz);
  // Where the line of sight enters the box and leaves it, or from the eye when that is inside.
  let inv = 1.0 / (ray + vec3f(1e-5));
  let a = (vec3f(-size.xy * ROOM, 0.0) - flame.eye.xyz) * inv;
  let b = (vec3f(size.xy * ROOM, size.z) - flame.eye.xyz) * inv;
  let entry = max(max(min(a.x, b.x), max(min(a.y, b.y), min(a.z, b.z))), 0.0);
  let leave = min(max(a.x, b.x), min(max(a.y, b.y), max(a.z, b.z)));
  let step = max(leave - entry, 0.0) / f32(STEPS);
  // Starting each pixel's steps at a different place hides the steps.
  var t = entry + step * fract(52.9829189 * fract(dot(in.clip.xy, vec2f(0.06711056, 0.00583715))));
  var light = vec3f(0.0);
  let time = flame.eye.w + flame.shape.y * 17.0;
  for (var i = 0; i < STEPS; i++) {
    light += glow(flame.eye.xyz + ray * t, size, flame.shape.x, time);
    t += step;
  }
  return vec4f(light * step * in.strength, 0.0);
}
