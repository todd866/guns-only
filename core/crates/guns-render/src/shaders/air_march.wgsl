// Walking along a sight line through the air and collecting the light scattered into it.
@group(1) @binding(0) var smooth_clamp: sampler;
@group(1) @binding(1) var transmittance: texture_2d<f32>;
@group(1) @binding(2) var bounces: texture_2d<f32>;

struct Sight {
  // Light gathered so far, for sunlight of strength 1 above the air, and what is still let through.
  light: vec3f,
  through: vec3f,
}

// Add a stretch of air of length dt centred t from the eye, looking along d.
fn add_air(s: Sight, h: f32, d: vec3f, t: f32, dt: f32) -> Sight {
  let mu = dot(d, frame.sun.xyz);
  let here = max(0.0, height_along(h, d.y, t));
  let sun_mu = ((PLANET + h) * frame.sun.y + t * mu) / (PLANET + here);
  let m = medium(here);
  let direct = sun_through_air(transmittance, smooth_clamp, here, sun_mu);
  let uv = vec2f(to_texels(sun_mu * 0.5 + 0.5, 32.0), to_texels(here / AIR_TOP, 32.0));
  let many = textureSampleLevel(bounces, smooth_clamp, uv, 0.0).rgb;
  let sent = direct * (m.molecules * molecule_phase(mu) + m.haze * haze_phase(mu)) + many * (m.molecules + m.haze);
  let fade = exp(-m.loss * dt);
  return Sight(s.light + s.through * sent * (1.0 - fade) / max(m.loss, vec3f(1e-9)), s.through * fade);
}
