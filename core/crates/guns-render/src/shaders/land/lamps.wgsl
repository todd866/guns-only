// Runway lights: round glows that face the eye and never shrink below about a pixel, so a runway can
// be found from ten miles off. One with a radius below zero lies on the ground, leaning as its first two colours say:
// what a street lamp lights.

struct V {
  @builtin(position) clip: vec4f,
  @location(0) disc: vec2f,
  @location(1) @interpolate(flat) light: vec3f,
}

@vertex fn vs(@builtin(vertex_index) i: u32, @location(0) at: vec4f, @location(1) light: vec4f) -> V {
  let q = vec2f(f32((i << 1u) & 2u), f32(i & 2u)) * 2.0 - 1.0;
  if (at.w < 0.0) {
    let out = q * -at.w;
    let c = frame.view_proj * vec4f(at.x + out.x, at.y + dot(out, light.xy) - fallen(at.xz), at.z + out.y, 1.0);
    return V(vec4f(c.xy, c.z * 1.01, c.w), q, vec3f(0.120, 0.076, 0.035) * light.a);
  }
  let p = vec3f(at.x, at.y - fallen(at.xz), at.z);
  let c = frame.view_proj * vec4f(p, 1.0);
  let least = 2.6 * frame.size.w;
  let real = at.w / max(c.w, 1.0) / frame.lens.y;
  let r = max(real, least);
  // A light too small to draw keeps its brightness by being drawn larger and dimmer, down to a floor. Far off,
  // the whole runway's lights fall on the same few pixels and add up, so there the floor falls away faster than
  // they crowd together: a spark in the haze at ten miles, and nothing at twenty.
  let crowded = min(4000.0 / max(c.w, 1.0), 1.0);
  let dim = max(real * real / (r * r), 0.12 * crowded * crowded * crowded * smoothstep(34000.0, 18000.0, c.w));
  let clip = vec4f(c.x + q.x * r * c.w * frame.size.y * frame.size.z, c.y + q.y * r * c.w, c.z * 1.002, c.w);
  let clear = through_air(vec3f(1.0), p) - through_air(vec3f(0.0), p);
  return V(clip, q, light.rgb * light.a * dim * max(clear, vec3f(0.0)));
}

@fragment fn fs(in: V) -> @location(0) vec4f {
  let a = max(1.0 - dot(in.disc, in.disc), 0.0);
  return vec4f(in.light * a * a, 0.0);
}
