// The solid noise that clouds are carved with, made once. It repeats without a seam.
//   r: large round billows    a: the same at a quarter of the size
//   g: torn wisps             b: soft unevenness
@group(0) @binding(0) var out: texture_storage_3d<rgba8unorm, write>;
@group(0) @binding(1) var finer: texture_3d<f32>;

const SIZE = 128.0;

// Three random numbers for a cell of the lattice, by Jarzynski and Olano's pcg3d.
fn random(cell: vec3i, period: i32, salt: u32) -> vec3f {
  let wrapped = ((cell % period) + period) % period;
  var v = (vec3u(wrapped) + salt * 101u) * 1664525u + 1013904223u;
  v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
  v ^= v >> vec3u(16u);
  v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
  return vec3f(v >> vec3u(8u)) / 16777216.0;
}

// Round tops standing against each other: 1 at scattered centres, dropping like the side of a ball
// into a sharp crease halfway to the next.
fn billows(p: vec3f, period: i32, salt: u32) -> f32 {
  let q = p * f32(period);
  let cell = vec3i(floor(q));
  var nearest = 1.0;
  for (var i = 0; i < 27; i++) {
    let c = cell + vec3i(i % 3, (i / 3) % 3, i / 9) - 1;
    let d = vec3f(c) + random(c, period, salt) - q;
    nearest = min(nearest, dot(d, d));
  }
  return 1.0 - nearest;
}

// Smooth noise around 0, by Perlin.
fn smooth_noise(p: vec3f, period: i32, salt: u32) -> f32 {
  let q = p * f32(period);
  let cell = vec3i(floor(q));
  let f = q - floor(q);
  let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
  var sum = 0.0;
  for (var i = 0; i < 8; i++) {
    let corner = vec3i(i & 1, (i >> 1) & 1, i >> 2);
    let slope = random(cell + corner, period, salt) * 2.0 - 1.0;
    let w = mix(1.0 - u, u, vec3f(corner));
    sum += w.x * w.y * w.z * dot(slope, f - vec3f(corner));
  }
  return sum;
}

@compute @workgroup_size(4, 4, 4) fn fill(@builtin(global_invocation_id) id: vec3u) {
  let p = (vec3f(id) + 0.5) / SIZE;
  let large = 0.68 * billows(p, 4, 1u) + 0.32 * billows(p, 9, 2u);
  let small = 0.62 * billows(p, 16, 3u) + 0.38 * billows(p, 31, 4u);
  // Wisps: thin sheets of still air, dragged sideways by slower swirls.
  let swirl = vec3f(smooth_noise(p, 4, 5u), smooth_noise(p, 4, 6u), smooth_noise(p, 4, 7u));
  let w = p + swirl * 0.16;
  let torn = 0.55 * abs(smooth_noise(w, 5, 8u)) + 0.3 * abs(smooth_noise(w, 11, 9u)) + 0.15 * abs(smooth_noise(w, 23, 10u));
  let soft = smooth_noise(p, 3, 11u) + 0.5 * smooth_noise(p, 7, 12u) + 0.25 * smooth_noise(p, 15, 13u);
  textureStore(out, id, vec4f(large, 1.0 - clamp(torn * 3.2, 0.0, 1.0), clamp(soft * 0.7 + 0.5, 0.0, 1.0), small));
}

// Each smaller copy averages eight texels of the one before.
@compute @workgroup_size(4, 4, 4) fn halve(@builtin(global_invocation_id) id: vec3u) {
  var sum = vec4f(0.0);
  for (var i = 0u; i < 8u; i++) {
    sum += textureLoad(finer, vec3i(id * 2u + vec3u(i & 1u, (i >> 1u) & 1u, i >> 2u)), 0);
  }
  textureStore(out, id, sum / 8.0);
}
