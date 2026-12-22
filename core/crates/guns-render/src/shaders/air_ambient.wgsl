// The light a surface receives from the whole sky and the ground, as nine numbers per colour
// (spherical harmonics), already averaged over the hemisphere each direction faces. Then the
// brightness of the ground itself, before the air in front of it, and the sunlight at the eye.
@group(1) @binding(0) var smooth_clamp: sampler;
@group(1) @binding(1) var transmittance: texture_2d<f32>;
@group(1) @binding(2) var sky_view: texture_2d<f32>;
@group(1) @binding(3) var<storage, read_write> out: array<vec4f, 11>;

const DIRECTIONS = 256;

// The ground, in sunlight and in what the sky overhead adds to it.
fn lit_ground(h: f32) -> vec3f {
  let sun = sun_through_air(transmittance, smooth_clamp, 0.0, frame.sun.y) * air.sun.rgb * max(frame.sun.y, 0.0);
  let sky = textureSampleLevel(sky_view, smooth_clamp, sky_view_uv(vec3f(0.0, 1.0, 0.0), h), 0.0).rgb;
  return air.ground.rgb * (sun + sky);
}

@compute @workgroup_size(1) fn main() {
  let h = eye_height();
  let ground = lit_ground(h);
  // Air between the eye and the ground straight below.
  let column = air.molecules.rgb * (1.0 - exp(-h * air.molecules.w)) / air.molecules.w + air.haze.y * (1.0 - exp(-h * air.haze.z)) / air.haze.z;
  let sun = air.sun.rgb * sun_through_air(transmittance, smooth_clamp, h, frame.sun.y);
  let overhead = textureSampleLevel(sky_view, smooth_clamp, sky_view_uv(vec3f(0.0, 1.0, 0.0), h), 0.0).rgb;
  // Clouds stand above an eye below them and below an eye above them, and are brightest from above.
  let over_clouds = smoothstep(1.4, 3.6, h);
  let cloud = sun * mix(0.28, 0.6, over_clouds) * smoothstep(-0.02, 0.1, frame.sun.y) + 0.7 * overhead;
  var sum = array<vec3f, 9>();
  for (var i = 0; i < DIRECTIONS; i++) {
    // An even spiral over the sphere.
    let y = 1.0 - (2.0 * f32(i) + 1.0) / f32(DIRECTIONS);
    let turn = f32(i) * 2.39996323;
    let across = sqrt(1.0 - y * y);
    let d = vec3f(across * cos(turn), y, across * sin(turn));
    var light = textureSampleLevel(sky_view, smooth_clamp, sky_view_uv(d, h), 0.0).rgb;
    let below = to_ground(h, d.y);
    if (below >= 0.0) { light += ground * exp(-column * below / h); }
    // They close up toward the horizon, where one hides the gap behind the next.
    let cover = 1.0 - pow(1.0 - air.ground.w, 1.0 + 0.5 * across / max(abs(y), 0.12));
    light = mix(light, cloud, cover * select(over_clouds, 1.0 - over_clouds, y > 0.0));
    sum[0] += light;
    sum[1] += light * d.y;
    sum[2] += light * d.z;
    sum[3] += light * d.x;
    sum[4] += light * d.x * d.y;
    sum[5] += light * d.y * d.z;
    sum[6] += light * (3.0 * d.z * d.z - 1.0);
    sum[7] += light * d.x * d.z;
    sum[8] += light * (d.x * d.x - d.y * d.y);
  }
  // Basis constants squared, times how much each band survives averaging over a hemisphere, times the
  // solid angle of a sample, over PI because the result is a brightness.
  const WEIGHT = array<f32, 9>(1.0, 2.0, 2.0, 2.0, 3.75, 3.75, 0.3125, 3.75, 0.9375);
  for (var k = 0; k < 9; k++) {
    out[k] = vec4f(sum[k] * WEIGHT[k] / f32(DIRECTIONS), 0.0);
  }
  out[9] = vec4f(ground, 0.0);
  out[10] = vec4f(sun, 0.0);
}
