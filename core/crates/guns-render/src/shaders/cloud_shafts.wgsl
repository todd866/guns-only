// The dark shafts between beams: air that clouds and hills keep the sun off.
const SHAFT_STEPS = select(6, 10, RICH);

// Every four by four pixels hold each sixteenth once, so averaging them removes the pattern.
fn stagger_16(pixel: vec2f) -> f32 {
  let p = vec2u(pixel);
  let q = p.x ^ p.y;
  let rank = ((q & 1u) << 3u) | ((p.y & 1u) << 2u) | (q & 2u) | ((p.y & 2u) >> 1u);
  return fract((f32(rank) + 0.5) / 16.0 + clouds.eye.w * 0.61803399);
}

// The share of this ray's haze light that is missing.
fn missing_light(d: vec3f, pixel: vec2f) -> f32 {
  if (frame.sun.y < 0.01) { return 0.0; }
  let ground = to_ground(eye_height(), d.y) * 1000.0;
  // Above the tops there is nothing to cast a shadow.
  let over = crossings(clouds.turn.w - frame.eye.w, d.y);
  let start = select(0.0, over.x, frame.eye.w > clouds.turn.w);
  var end = select(FARTHEST, ground, ground > 0.0);
  if (frame.eye.w <= clouds.turn.w) { end = min(end, over.y); }
  end = min(end, start + 45000.0);
  if (start < 0.0 || end <= start) { return 0.0; }
  let jitter = stagger_16(pixel);
  let mu = dot(d, frame.sun.xyz);
  var lost = 0.0;
  for (var i = 0; i < SHAFT_STEPS; i++) {
    let a = f32(i) / f32(SHAFT_STEPS);
    let b = f32(i + 1) / f32(SHAFT_STEPS);
    let t = start + (end - start) * mix(a * a, b * b, jitter);
    let p = d * t;
    let m = medium(max(height_along(eye_height(), d.y, t * 0.001), 0.0));
    let sent = m.molecules.g * molecule_phase(mu) + m.haze * haze_phase(mu);
    lost += (1.0 - cloud_shadow(p) * hill_shadow(p)) * sent * air_between(p).through.g * (b * b - a * a);
  }
  let sun = sun_through_air(transmittance, smooth_clamp, 1.0, frame.sun.y).g * air.sun.g * PI;
  // Light that has already bounced about the sky fills the shade a little.
  return clamp(0.8 * lost * (end - start) * 0.001 * sun / max(clear_sky(d).g, 1e-3), 0.0, 0.6);
}
