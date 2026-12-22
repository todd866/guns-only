// Triangular noise of one display step, so a clear sky does not band on a large panel.
fn dither(p: vec2f) -> f32 {
  let a = fract(52.9829189 * fract(dot(p, vec2f(0.06711056, 0.00583715))));
  let b = fract(52.9829189 * fract(dot(p + 17.3, vec2f(0.06711056, 0.00583715))));
  return (a + b - 1.0) / 255.0;
}

// The target encodes light for the display itself, so hand it light.
fn displayed(root: vec3f, pixel: vec2f) -> vec4f {
  let c = max(root + dither(pixel), vec3f(0.0));
  return vec4f(c * c, 1.0);
}
