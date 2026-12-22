// High cirrus seen flat, made once: ice crystals falling out of small tufts and combed into long
// strands by the wind. It repeats without a seam.
//   r: strands   g: fine fibres   b: where there is any at all
@group(0) @binding(0) var out: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(1) var finer: texture_2d<f32>;

const SIZE = 512.0;

fn random(cell: vec2i, period: vec2i, salt: u32) -> vec2f {
  let c = vec2u(((cell % period) + period) % period);
  var v = vec3u(c, salt) * 1664525u + 1013904223u;
  v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
  v ^= v >> vec3u(16u);
  v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
  return vec2f(v.xy >> vec2u(8u)) / 16777216.0;
}

fn smooth_noise(p: vec2f, period: vec2i, salt: u32) -> f32 {
  let q = p * vec2f(period);
  let cell = vec2i(floor(q));
  let f = q - floor(q);
  let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
  var sum = 0.0;
  for (var i = 0; i < 4; i++) {
    let corner = vec2i(i & 1, i >> 1);
    let w = mix(1.0 - u, u, vec2f(corner));
    sum += w.x * w.y * dot(random(cell + corner, period, salt) * 2.0 - 1.0, f - vec2f(corner));
  }
  return sum;
}

@compute @workgroup_size(8, 8) fn fill(@builtin(global_invocation_id) id: vec3u) {
  let p = (vec2f(id.xy) + 0.5) / SIZE;
  // Strands run along x and hook gently aside.
  let hook = vec2f(0.10 * smooth_noise(p, vec2i(2, 3), 1u), 0.13 * smooth_noise(p, vec2i(3, 2), 2u) + 0.03 * smooth_noise(p, vec2i(7, 9), 3u));
  let q = p + hook;
  let strands = smooth_noise(q, vec2i(3, 22), 4u) + 0.55 * smooth_noise(q, vec2i(5, 47), 5u);
  let fibres = smooth_noise(q, vec2i(6, 96), 6u) + 0.6 * smooth_noise(q, vec2i(11, 190), 7u);
  let patches = smooth_noise(p, vec2i(3, 4), 8u) + 0.5 * smooth_noise(p, vec2i(7, 8), 9u) + 0.25 * smooth_noise(p, vec2i(13, 17), 10u);
  textureStore(out, id.xy, vec4f(clamp(vec3f(strands, fibres, patches) * vec3f(0.85, 0.8, 0.9) + 0.5, vec3f(0.0), vec3f(1.0)), 1.0));
}

// Each smaller copy averages four texels of the one before.
@compute @workgroup_size(8, 8) fn halve(@builtin(global_invocation_id) id: vec3u) {
  var sum = vec4f(0.0);
  for (var i = 0u; i < 4u; i++) {
    sum += textureLoad(finer, vec2i(id.xy * 2u + vec2u(i & 1u, i >> 1u)), 0);
  }
  textureStore(out, id.xy, sum / 4.0);
}
