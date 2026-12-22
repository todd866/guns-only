// Light that has scattered twice or more, taken to be equally bright from every side. For each
// height and sun angle: the second bounce, then the sum of all later ones as a geometric series.
// Computed when the air changes.
@group(1) @binding(0) var smooth_clamp: sampler;
@group(1) @binding(1) var transmittance: texture_2d<f32>;
@group(1) @binding(2) var out: texture_storage_2d<rgba16float, write>;

const SIZE = 32.0;
const STEPS = 20;
const TURNS = 8;

@compute @workgroup_size(8, 8) fn main(@builtin(global_invocation_id) id: vec3u) {
  let uv = (vec2f(id.xy) + 0.5) / SIZE;
  let sun_mu = from_texels(uv.x, SIZE) * 2.0 - 1.0;
  let h = max(0.001, from_texels(uv.y, SIZE) * (AIR_TOP - 0.01));
  let sun = vec3f(sqrt(1.0 - sun_mu * sun_mu), sun_mu, 0.0);

  var second = vec3f(0.0);
  var share = vec3f(0.0);
  for (var i = 0; i < TURNS * TURNS; i++) {
    let a = (vec2f(f32(i % TURNS), f32(i / TURNS)) + 0.5) / f32(TURNS);
    let mu = 1.0 - 2.0 * a.y;
    let across = sqrt(1.0 - mu * mu);
    let d = vec3f(across * cos(2.0 * PI * a.x), mu, across * sin(2.0 * PI * a.x));
    let ground = to_ground(h, mu);
    let far = select(ground, to_space(h, mu), ground < 0.0);
    let dt = far / f32(STEPS);
    var through = vec3f(1.0);
    for (var k = 0; k < STEPS; k++) {
      let t = (f32(k) + 0.5) * dt;
      let here = max(0.0, height_along(h, mu, t));
      let here_mu = ((PLANET + h) * sun_mu + t * dot(d, sun)) / (PLANET + here);
      let m = medium(here);
      let fade = exp(-m.loss * dt);
      // Exact for a step of even air, so few steps are enough.
      let gained = through * (1.0 - fade) / max(m.loss, vec3f(1e-9)) * (m.molecules + m.haze);
      share += gained;
      second += gained * sun_through_air(transmittance, smooth_clamp, here, here_mu) / (4.0 * PI);
      through *= fade;
    }
    if (ground >= 0.0) {
      let ground_mu = ((PLANET + h) * sun_mu + ground * dot(d, sun)) / PLANET;
      let lit = sun_through_air(transmittance, smooth_clamp, 0.0, ground_mu) * max(ground_mu, 0.0);
      second += through * lit * air.ground.rgb / PI;
    }
  }
  // Averages over the sphere of directions.
  let n = f32(TURNS * TURNS);
  textureStore(out, id.xy, vec4f(second / n / (1.0 - share / n), 1.0));
}
