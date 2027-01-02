// The middle of a paved road, drawn before the ground and a little under the sheet that made.wgsl lays over it: the ground
// there is never seen, and is the dearest thing in a street to work out. See `bed` in made.rs.

// The sheets run this far above the ground, and the bed this far below them.
const UNDER: f32 = 0.05;
// So far in from its edge a road may let through what lies under it, in metres.
const RAGGED: f32 = 1.3;

@vertex fn vs(@location(0) at: vec4i, @location(1) side: vec2f, @location(2) kept: vec2u, @location(3) origin: vec4f) -> @builtin(position) vec4f {
  var p = vec3f(at.xyz) / 16.0 + origin.xyz;
  let half_width = f32(kept.x) * 0.25;
  let away = length(p);
  let pixel = away * 2.0 * frame.lens.y * frame.size.w;
  // How far across the road one pixel reaches: seen flat, a road that runs across the view blurs away long before one ahead.
  let sight = p.xz / max(length(p.xz), 0.01);
  let across = side / max(length(side), 0.01);
  let reach = pixel * (1.0 + abs(dot(sight, across)) * away / max(abs(p.y), 0.4));
  let inside = min(half_width, RAGGED + 1.6 * reach);
  // The last field holds how much the road rises toward its middle, in 4096ths.
  p += vec3f(side.x, 0.0, side.y) * (127.0 / 63.0 * (half_width - inside));
  p.y += f32(at.w) / 4096.0 * inside - UNDER - fallen(p.xz);
  var clip = frame.view_proj * vec4f(p, 1.0);
  clip.z *= 1.0 + 0.0006 + 0.006 * smoothstep(1500.0, 9000.0, away);
  return clip;
}

// Hidden under the road. Should a hair of it ever show, it is a road's grey.
@fragment fn fs() -> @location(0) vec4f {
  return vec4f(mix(vec3f(0.08), vec3f(0.30), land.look.w) * sky_light(vec3f(0.0, 1.0, 0.0)), 1.0);
}
