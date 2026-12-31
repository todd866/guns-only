// How deep in cloud each point of the field is, looking toward the sun, the sky and the ground.
// Made once for each position of the sun.
//   r: toward the sun   g: average over the sky   b: average over the ground
//   a: how worn the cloud is, from 0 for crisp young heads to 1 for shreds
@group(0) @binding(0) var tiled: sampler;
@group(0) @binding(1) var hull: texture_3d<f32>;
// xyz: toward the sun, in the field's axes. w: first output slice.
@group(0) @binding(2) var<uniform> sun: vec4f;
@group(0) @binding(3) var out: texture_storage_3d<rgba8unorm, write>;

// Depth of cloud from q along d, looked at in `steps` strides, each a little longer than the last.
fn depth(q: vec3f, d: vec3f, first: f32, steps: i32) -> f32 {
  var t = 0.0;
  var dt = first;
  var sum = 0.0;
  for (var i = 0; i < steps; i++) {
    let p = q + d * (t + dt * 0.5);
    if (p.z > CLOUD_CEILING || p.z < CLOUD_FLOOR) { break; }
    let away = hull_at(p);
    // Billows take some fifty metres off the hull on average.
    let density = smoothstep(20.0, 110.0, -away) * smoothstep(CLOUD_BASE - 20.0, CLOUD_BASE + 60.0, p.z);
    sum += density * dt * CLOUD_LOSS;
    t += dt;
    dt = max(dt * 1.12, away * 0.6);
  }
  return sum;
}

fn hull_at(q: vec3f) -> f32 { return textureSampleLevel(hull, tiled, field_uvw(q), 0.0).r * 2.0 * CLOUD_REACH - CLOUD_REACH; }

// Smooth random numbers over the ground, `n` of them to the tile each way.
fn patches(at: vec2f, n: f32) -> f32 {
  let p = at / CLOUD_TILE * n;
  let cell = floor(p);
  let f = p - cell;
  let u = f * f * (3.0 - 2.0 * f);
  var row = vec2f(0.0);
  for (var i = 0; i < 4; i++) {
    let corner = vec2f(f32(i & 1), f32(i >> 1));
    let c = vec2u((cell + corner) - n * floor((cell + corner) / n));
    // Any well mixed whole-number hash will do.
    var h = (c.x * 0x9e3779b1u) ^ (c.y * 0x85ebca77u);
    h = (h ^ (h >> 15u)) * 0x2c1b3c6du;
    h = (h ^ (h >> 12u)) * 0x297a2d39u;
    row[i >> 1] += f32((h ^ (h >> 15u)) >> 8u) / 16777216.0 * select(1.0 - u.x, u.x, (i & 1) == 1);
  }
  return mix(row.x, row.y, u.y);
}

// Some clouds are old all through, and every cloud frays on the side the wind carries it to.
fn worn(q: vec3f) -> f32 {
  // The field lies so that the wind blows this way.
  let wind = vec3f(0.8944272, 0.4472136, 0.0) * 170.0;
  let lee = smoothstep(-20.0, 230.0, hull_at(q - wind * 0.4) * -1.0 + hull_at(q + wind));
  let age = smoothstep(0.55, 0.85, 0.7 * patches(q.xy, 24.0) + 0.3 * patches(q.xy, 64.0));
  return clamp(0.75 * age + 0.55 * lee, 0.0, 1.0);
}

fn kept(depth: f32) -> f32 { return 1.0 / (1.0 + depth / 8.0); }

@compute @workgroup_size(8, 8, 1) fn main(@builtin(global_invocation_id) local: vec3u) {
  let id = local + vec3u(0u, 0u, u32(sun.w));
  let size = vec3f(textureDimensions(out));
  let uvw = (vec3f(id) + 0.5) / size;
  let q = vec3f(uvw.xy * CLOUD_TILE, mix(CLOUD_FLOOR, CLOUD_CEILING, uvw.z));
  let to_sun = kept(depth(q, sun.xyz, 50.0, 48));
  var sky = kept(depth(q, vec3f(0.0, 0.0, 1.0), 70.0, 16));
  var ground = kept(depth(q, vec3f(0.0, 0.0, -1.0), 70.0, 16));
  for (var i = 0; i < 5; i++) {
    let turn = f32(i) * 1.2566371;
    let aside = vec2f(cos(turn), sin(turn)) * 0.8;
    sky += kept(depth(q, vec3f(aside, 0.6), 80.0, 14));
    ground += kept(depth(q, vec3f(aside, -0.6), 80.0, 14));
  }
  textureStore(out, id, vec4f(to_sun, sky / 6.0, ground / 6.0, worn(q)));
}
