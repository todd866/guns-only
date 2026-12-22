// How deep in cloud each point of the field is, looking toward the sun, the sky and the ground.
// Made once for each position of the sun.
//   r: toward the sun   g: average over the sky   b: average over the ground
@group(0) @binding(0) var tiled: sampler;
@group(0) @binding(1) var hull: texture_3d<f32>;
// xyz: toward the sun, in the field's axes.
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
    let away = textureSampleLevel(hull, tiled, field_uvw(p), 0.0).r * 2.0 * CLOUD_REACH - CLOUD_REACH;
    // Billows take some fifty metres off the hull on average.
    let density = smoothstep(20.0, 110.0, -away) * smoothstep(CLOUD_BASE - 20.0, CLOUD_BASE + 60.0, p.z);
    sum += density * dt * CLOUD_LOSS;
    t += dt;
    dt = max(dt * 1.12, away * 0.6);
  }
  return sum;
}

fn kept(depth: f32) -> f32 { return 1.0 / (1.0 + depth / 8.0); }

@compute @workgroup_size(4, 4, 4) fn main(@builtin(global_invocation_id) id: vec3u) {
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
  textureStore(out, id, vec4f(to_sun, sky / 6.0, ground / 6.0, 1.0));
}
