// How a surface with a sheen reflects light, for jets, glass and anything else that is not matt.
// Light arrives in the units of light.wgsl, where a white matt surface facing it glows with the
// same number.

fn fifth(x: f32) -> f32 {
  let s = x * x;
  return s * s * x;
}

// The blurred image of a small bright source: the GGX distribution with height-correlated masking.
// `f0` is the reflection seen looking straight at the surface.
fn shine(n: vec3f, v: vec3f, l: vec3f, rough: f32, f0: vec3f) -> vec3f {
  let nl = saturate(dot(n, l));
  let nv = abs(dot(n, v)) + 1e-4;
  let h = normalize(v + l);
  let nh = saturate(dot(n, h));
  let a = rough * rough;
  let a2 = a * a;
  // Written with the cross product, because nh is too close to 1 for its square to be exact.
  let c = cross(n, h);
  let w = dot(c, c) + a2 * nh * nh;
  let spread = a2 / (w * w);
  let masking = 0.5 / (nl * sqrt(nv * nv * (1.0 - a2) + a2) + nv * sqrt(nl * nl * (1.0 - a2) + a2) + 1e-5);
  return (f0 + (1.0 - f0) * fifth(1.0 - saturate(dot(v, h)))) * (spread * masking * nl);
}

// Share of an even surrounding light that a surface reflects (Karis, "Physically Based Shading on
// Mobile"), including the light that bounces more than once between its bumps.
fn sheen(f0: vec3f, rough: f32, nv: f32) -> vec3f {
  let r = rough * vec4f(-1.0, -0.0275, -0.572, 0.022) + vec4f(1.0, 0.0425, 1.04, -0.04);
  let a = min(r.x * r.x, exp2(-9.28 * nv)) * r.x + r.y;
  let ab = vec2f(-1.04, 1.04) * a + r.zw;
  let once = f0 * ab.x + ab.y;
  return once * (1.0 + f0 * (1.0 / (ab.x + ab.y) - 1.0));
}

// Roughness widened by how fast the surface turns across one pixel, so that a sharp curve gives a
// steady line of light instead of sparks (Tokuyoshi and Kaplanyan, 2019).
fn steady(rough: f32, dx: vec3f, dy: vec3f) -> f32 {
  let turn = min(0.5 * (dot(dx, dx) + dot(dy, dy)), 0.18);
  let a = rough * rough;
  return sqrt(sqrt(min(a * a + turn, 1.0)));
}
